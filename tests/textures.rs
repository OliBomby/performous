use performous_core::textures::{ffi::Raster, new_jobs, resize_pixels};

#[test]
fn cancellation_covers_pending_decoding_and_completed_uploads() {
    let queue = new_jobs();
    let pending = queue.enqueue(b"a").unwrap();
    let decoding = queue.enqueue(b"b").unwrap();
    queue.cancel(pending);
    assert_eq!(queue.wait().ticket, decoding);
    queue.cancel(decoding);
    let same = queue.enqueue(b"b").unwrap();
    assert!(same > decoding);
    queue.finish(Raster {
        ticket: decoding,
        ..Default::default()
    });
    assert!(queue.take_ready().is_empty());
    let load = queue.wait();
    assert_eq!(load.ticket, same);
    assert_eq!(load.path, b"b");
    queue.finish(Raster {
        ticket: same,
        ..Default::default()
    });
    queue.cancel(same);
    assert!(queue.take_ready().is_empty());
}

#[test]
fn completion_moves_the_original_allocation_and_is_applied_once() {
    let queue = new_jobs();
    let ticket = queue.enqueue(b"card").unwrap();
    let empty = queue.enqueue(b"").unwrap();
    assert_eq!(queue.wait().ticket, ticket);
    let pixels = vec![42; 640 * 480 * 4];
    let allocation = pixels.as_ptr();
    queue.finish(Raster {
        ticket,
        pixels,
        width: 640,
        height: 480,
        ..Default::default()
    });
    let batch = queue.take_ready();
    let result = &batch[0];
    assert_eq!(
        (result.ticket, result.width, result.height),
        (ticket, 640, 480)
    );
    assert_eq!(result.pixels.as_ptr(), allocation);
    assert_eq!(batch[1].ticket, empty);
    assert!(queue.take_ready().is_empty());
}

#[test]
fn stopping_interrupts_idle_work_and_drops_inflight_and_pending_results() {
    let queue = new_jobs();
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| queue.wait());
        queue.stop();
        assert_eq!(handle.join().unwrap().ticket, 0);
    });
    let queue = new_jobs();
    let ticket = queue.enqueue(b"a").unwrap();
    queue.enqueue(b"b").unwrap();
    let load = queue.wait();
    assert_eq!(load.ticket, ticket);
    queue.stop();
    queue.finish(Raster {
        ticket,
        ..Default::default()
    });
    assert!(queue.take_ready().is_empty());
    assert_eq!(queue.wait().ticket, 0);
    assert!(queue.enqueue(b"c").is_err());
}

#[test]
fn allocation_failure_does_not_destroy_existing_pixels() {
    let mut pixels = vec![42, 43];
    assert!(resize_pixels(&mut pixels, usize::MAX).is_err());
    resize_pixels(&mut pixels, 4).unwrap();
    assert_eq!(pixels, [42, 43, 0, 0]);
}

#[test]
fn camera_replaces_pending_frames_preserves_bgr_and_aligns_rows_for_upload() {
    use performous_core::textures::{camera, ffi::Format};
    let c = camera();
    c.pause(false);
    assert!(c.submit(1, 2, usize::MAX, &[0; 7]).is_err());
    assert!(c.submit(1, 2, 3, &[0; 5]).is_err());
    assert!(c.submit(1, 2, 0, &[0; 9]).is_err());
    c.submit(1, 2, 3, &[0; 6]).unwrap();
    c.submit(1, 2, 5, &[1, 2, 3, 99, 99, 4, 5, 6]).unwrap();
    let first = c.take();
    assert_eq!(first.format, Format::Bgr);
    assert_eq!(first.pixels, [1, 2, 3, 0, 4, 5, 6, 0]);
    assert_eq!(c.take().width, 0);
    let allocation = first.pixels.as_ptr();
    c.recycle(first.pixels);
    c.submit(1, 2, 3, &[9; 6]).unwrap();
    assert_eq!(c.take().pixels.as_ptr(), allocation);
    c.submit(1, 2, 3, &[9; 6]).unwrap();
    c.pause(true);
    assert_eq!(c.take().width, 0);
    c.shutdown();
    assert!(!c.sleep());
    assert!(!c.running());
}
