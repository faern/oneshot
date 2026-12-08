#![cfg(all(feature = "async", not(oneshot_loom)))]

use core::mem;
use core::time::Duration;

mod helpers;
use helpers::DropCounter;

#[tokio::test]
async fn send_before_await_tokio() {
    let (sender, receiver) = oneshot::channel();
    assert!(sender.send(19i128).is_ok());
    assert_eq!(receiver.await, Ok(19i128));
}

#[async_std::test]
async fn send_before_await_async_std() {
    let (sender, receiver) = oneshot::channel();
    assert!(sender.send(19i128).is_ok());
    assert_eq!(receiver.await, Ok(19i128));
}

#[tokio::test]
async fn await_with_dropped_sender_tokio() {
    let (sender, receiver) = oneshot::channel::<u128>();
    mem::drop(sender);
    receiver.await.unwrap_err();
}

#[async_std::test]
async fn await_with_dropped_sender_async_std() {
    let (sender, receiver) = oneshot::channel::<u128>();
    mem::drop(sender);
    receiver.await.unwrap_err();
}

#[tokio::test]
async fn await_before_send_tokio() {
    let (sender, receiver) = oneshot::channel();
    let (message, counter) = DropCounter::new(79u128);
    let t = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(10)).await;
        sender.send(message)
    });
    let returned_message = receiver.await.unwrap();
    assert_eq!(counter.count(), 0);
    assert_eq!(*returned_message.value(), 79u128);
    mem::drop(returned_message);
    assert_eq!(counter.count(), 1);
    t.await.unwrap().unwrap();
}

#[async_std::test]
async fn await_before_send_async_std() {
    let (sender, receiver) = oneshot::channel();
    let (message, counter) = DropCounter::new(79u128);
    let t = async_std::task::spawn(async move {
        async_std::task::sleep(Duration::from_millis(10)).await;
        sender.send(message)
    });
    let returned_message = receiver.await.unwrap();
    assert_eq!(counter.count(), 0);
    assert_eq!(*returned_message.value(), 79u128);
    mem::drop(returned_message);
    assert_eq!(counter.count(), 1);
    t.await.unwrap();
}

#[tokio::test]
async fn await_before_send_then_drop_sender_tokio() {
    let (sender, receiver) = oneshot::channel::<u128>();
    let t = tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(10)).await;
        mem::drop(sender);
    });
    assert!(receiver.await.is_err());
    t.await.unwrap();
}

#[async_std::test]
async fn await_before_send_then_drop_sender_async_std() {
    let (sender, receiver) = oneshot::channel::<u128>();
    let t = async_std::task::spawn(async {
        async_std::task::sleep(Duration::from_millis(10)).await;
        mem::drop(sender);
    });
    assert!(receiver.await.is_err());
    t.await;
}

#[tokio::test]
async fn poll_receiver_then_drop_it() {
    let (sender, receiver) = oneshot::async_channel::<()>();
    // This will poll the receiver and then give up after 100 ms.
    tokio::time::timeout(Duration::from_millis(100), receiver)
        .await
        .unwrap_err();
    // Make sure the receiver has been dropped by the runtime.
    assert!(sender.send(()).is_err());
}

#[test]
fn dropping_sender_disconnects_async_receiver() {
    let (sender, receiver) = oneshot::async_channel::<()>();
    assert!(!sender.is_closed());
    assert!(!receiver.is_closed());
    drop(sender);
    assert!(receiver.is_closed());
}

#[test]
fn async_receiver_has_message() {
    let (sender, receiver) = oneshot::async_channel();
    assert!(!receiver.has_message());
    assert!(sender.send(19i128).is_ok());

    assert!(receiver.has_message());
}

fn race_poll_then_drop(send_message: bool) {
    use std::future::Future;
    use std::hint::black_box;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll, Wake, Waker};

    struct CountingWaker(AtomicUsize);
    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[cfg(feature = "std")]
    const SLOT: usize = 32;
    #[cfg(not(feature = "std"))]
    const SLOT: usize = 24;

    const BATCHES: usize = 4096;
    const BATCH_SIZE: usize = 64;

    let tracker = Arc::new(CountingWaker(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&tracker));

    for _ in 0..BATCHES {
        let mut txs = Vec::with_capacity(BATCH_SIZE);
        let mut rxs = Vec::with_capacity(BATCH_SIZE);
        let mut cx = Context::from_waker(&waker);
        for _ in 0..BATCH_SIZE {
            let (tx, mut rx) = oneshot::async_channel::<i32>();
            assert_eq!(Pin::new(&mut rx).poll(&mut cx), Poll::Pending);
            txs.push(tx);
            rxs.push(rx);
        }

        let start = std::sync::Barrier::new(2);
        std::thread::scope(|s| {
            let t = s.spawn(|| {
                start.wait();
                for tx in txs {
                    if send_message {
                        let _ = tx.send(999);
                    } else {
                        drop(tx);
                    }
                }
            });

            start.wait();
            let mut poison = Vec::with_capacity(BATCH_SIZE);
            for rx in rxs.into_iter().rev() {
                drop(rx);
                poison.push(black_box(Box::new([0xAAu8; SLOT])));
            }
            t.join().unwrap();

            for buf in &poison {
                assert_eq!(
                    **buf, [0xAAu8; SLOT],
                    "use-after-free corrupted channel slot"
                );
            }
        });
    }

    drop(waker);
    assert_eq!(Arc::strong_count(&tracker), 1, "waker refcount imbalance");
}

#[test]
fn poll_then_drop_receiver_while_sending() {
    race_poll_then_drop(true);
}

#[test]
fn poll_then_drop_receiver_while_dropping_sender() {
    race_poll_then_drop(false);
}
