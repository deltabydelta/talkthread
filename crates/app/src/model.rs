//! The model for the styles. It is too large to be packed, so it is fetched once, and only when the user asks for it.
//! This is the app's only use of the internet.
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Model {
    pub file: PathBuf,
    address: String,
    checksum: String,
    pub size: u64,
    /// How much is there while it is being fetched, else `RESTING`.
    loaded: AtomicU64,
}

const RESTING: u64 = u64::MAX;

impl Model {
    /// Qwen 3.5 with two billion values, compressed (Apache 2.0). It kept every fact in 80 dictated texts, where the size
    /// below it did not (`tools/styles_test.py`).
    pub fn styles(folder: PathBuf) -> Self {
        const NAME: &str = "Qwen3.5-2B-Q4_K_M.gguf";
        const PLACE: &str = "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve";
        const VERSION: &str = "f6d5376be1edb4d416d56da11e5397a961aca8ae";
        Self {
            file: folder.join(NAME),
            address: format!("{PLACE}/{VERSION}/{NAME}"),
            checksum: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223".into(),
            size: 1_280_835_840,
            loaded: AtomicU64::new(RESTING),
        }
    }

    pub fn there(&self) -> bool {
        self.file.metadata().is_ok_and(|file| file.len() == self.size)
    }

    /// From 0 to 1 while it is being fetched.
    pub fn progress(&self) -> Option<f64> {
        let loaded = self.loaded.load(Ordering::Relaxed);
        (loaded != RESTING).then_some(loaded as f64 / self.size as f64)
    }

    /// Fetches the file, and continues where an earlier try has stopped. Only a file with the right checksum gets its name.
    pub fn fetch(&self) -> Result<(), String> {
        if self.loaded.compare_exchange(RESTING, 0, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return Ok(()); // it is on its way already
        }
        let end = self.load();
        self.loaded.store(RESTING, Ordering::Release);
        end
    }

    fn load(&self) -> Result<(), String> {
        let written = |e: std::io::Error| format!("The styles model could not be saved: {e}");
        let part = self.file.with_extension("part");
        std::fs::create_dir_all(self.file.parent().unwrap_or(&self.file)).map_err(written)?;
        let mut file = OpenOptions::new().create(true).append(true).read(true).open(&part).map_err(written)?;
        let mut sum = Sha256::new();
        let mut there =
            std::io::copy(&mut File::open(&part).map_err(written)?, &mut Sink(&mut sum)).map_err(written)?;
        if there < self.size {
            let asked = ureq::get(&self.address);
            let asked = if there > 0 { asked.header("Range", format!("bytes={there}-")) } else { asked };
            let answer = asked.call().map_err(|e| format!("The styles model could not be downloaded: {e}"))?;
            if there > 0 && answer.status() != 206 {
                (there, sum) = (0, Sha256::new()); // the server sends the whole file again
                file.set_len(0).map_err(written)?;
            }
            let (mut from, mut piece) = (answer.into_body().into_reader(), vec![0; 1 << 17]);
            while there <= self.size {
                self.loaded.store(there, Ordering::Relaxed);
                let read = from.read(&mut piece).map_err(|e| format!("The connection was lost. Try again: {e}"))?;
                if read == 0 {
                    break;
                }
                file.write_all(&piece[..read]).map_err(written)?;
                sum.update(&piece[..read]);
                there += read as u64;
            }
        }
        if there < self.size {
            return Err("The connection was lost. Try again, and it goes on from there".into());
        }
        let sum: String = sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if sum != self.checksum {
            let _ = std::fs::remove_file(&part);
            return Err("The styles model did not arrive as it should. Try again".into());
        }
        std::fs::rename(part, &self.file).map_err(written)
    }
}

struct Sink<'a>(&'a mut Sha256);

impl Write for Sink<'_> {
    fn write(&mut self, piece: &[u8]) -> std::io::Result<usize> {
        self.0.update(piece);
        Ok(piece.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    const WHOLE: &[u8] = b"a model of nineteen";

    /// A server that answers one time per entry. The number is how many bytes it sends before it hangs up.
    fn server(sends: &'static [usize], knows_ranges: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/model", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for most in sends {
                let (mut to, _) = listener.accept().unwrap();
                let lines = BufReader::new(to.try_clone().unwrap()).lines().map_while(Result::ok);
                let asked: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
                let from = asked
                    .iter()
                    .find_map(|l| l.to_lowercase().strip_prefix("range: bytes=")?.trim_end_matches('-').parse().ok());
                let from: usize = from.filter(|_| knows_ranges).unwrap_or(0);
                let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                let rest = &WHOLE[from..];
                write!(to, "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", rest.len()).unwrap();
                to.write_all(&rest[..rest.len().min(*most)]).unwrap();
            }
        });
        address
    }

    fn model(folder: &tempfile::TempDir, address: String, content: &[u8]) -> Model {
        let checksum = Sha256::digest(content).iter().map(|b| format!("{b:02x}")).collect();
        let loaded = AtomicU64::new(RESTING);
        Model { file: folder.path().join("in/model.gguf"), address, checksum, size: WHOLE.len() as u64, loaded }
    }

    #[test]
    fn it_arrives_whole() {
        let folder = tempfile::tempdir().unwrap();
        let model = model(&folder, server(&[99], true), WHOLE);
        assert!(!model.there());
        model.fetch().unwrap();
        assert!(model.there() && model.progress().is_none());
        assert_eq!(std::fs::read(&model.file).unwrap(), WHOLE);
    }

    #[test]
    fn it_goes_on_after_a_lost_connection() {
        for knows_ranges in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let model = model(&folder, server(&[7, 99], knows_ranges), WHOLE);
            assert!(model.fetch().unwrap_err().contains("connection"));
            assert!(!model.there());
            model.fetch().unwrap();
            assert_eq!(std::fs::read(&model.file).unwrap(), WHOLE);
        }
    }

    #[test]
    fn a_changed_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let model = model(&folder, server(&[99], true), b"another model of 19");
        assert!(model.fetch().unwrap_err().contains("did not arrive"));
        assert!(!model.there() && !model.file.with_extension("part").exists());
    }

    /// The real file from the real place: 1.3 GB, deleted afterwards. Run it before a release that changes the model:
    /// `cargo test -p talkthread --release -- --ignored the_real_model`
    #[test]
    #[ignore = "downloads 1.3 GB"]
    fn the_real_model_arrives() {
        let folder = tempfile::tempdir().unwrap();
        let model = Model::styles(folder.path().join("models"));
        assert!(!model.there());
        std::thread::scope(|threads| {
            let end = threads.spawn(|| model.fetch());
            let mut seen = 0.0;
            while !end.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let now = model.progress().unwrap_or(1.0);
                assert!(now >= seen, "the progress went back from {seen} to {now}");
                seen = now;
            }
            end.join().unwrap().unwrap();
        });
        assert!(model.there() && model.progress().is_none());
    }
}
