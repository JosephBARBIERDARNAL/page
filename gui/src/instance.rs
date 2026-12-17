//! Forward desktop file associations from subsequent launches over a local
//! socket. The private rendezvous file contains a token, never a PDF path.
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::PathBuf,
    sync::mpsc::Sender,
    time::Duration,
};

pub fn forward(paths: &[PathBuf], send: Sender<Vec<PathBuf>>) -> io::Result<bool> {
    let dir = crate::preferences::directory()?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("session.lock"))?;
    let endpoint = dir.join("session.name");
    if let Err(e) = lock.try_lock() {
        if let std::fs::TryLockError::Error(e) = e {
            return Err(e);
        }
        for _ in 0..10 {
            if let Ok(name) = fs::read_to_string(&endpoint)
                && let Ok(mut stream) = Stream::connect(name.to_ns_name::<GenericNamespaced>()?)
            {
                stream.set_send_timeout(Some(Duration::from_secs(2)))?;
                serde_json::to_writer(&mut stream, paths)?;
                stream.write_all(b"\n")?;
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        return Err(io::Error::other("Desktop session unavailable"));
    }
    let name = format!("page-{}", uuid::Uuid::new_v4());
    let listener = ListenerOptions::new()
        .name(name.as_str().to_ns_name::<GenericNamespaced>()?)
        .create_sync()?;
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    file.write_all(name.as_bytes())?;
    file.persist(&endpoint)?;
    std::thread::spawn(move || {
        let _lock = lock;
        for stream in listener.incoming().flatten() {
            if stream
                .set_recv_timeout(Some(Duration::from_secs(2)))
                .is_err()
            {
                continue;
            }
            let mut line = Vec::new();
            if BufReader::new(stream.take(1024 * 1024))
                .read_until(b'\n', &mut line)
                .is_ok()
                && let Ok(paths) = serde_json::from_slice::<Vec<PathBuf>>(&line)
                && send.send(paths).is_err()
            {
                break;
            }
        }
    });
    Ok(false)
}
