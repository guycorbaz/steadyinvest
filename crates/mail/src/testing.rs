//! A small SMTP server without encryption, which keeps what it receives.

use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

pub struct TestSmtp {
    pub port: u16,
    received: Arc<Mutex<Vec<String>>>,
}

/// How it answers an attempt to sign in, or a recipient.
#[derive(Clone, Default)]
pub struct Answers {
    pub sign_in: Option<String>,
    pub recipient: Option<String>,
}

impl TestSmtp {
    /// # Panics
    /// When this machine gives no port.
    pub async fn start(answers: Answers) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let port = listener.local_addr().expect("its address").port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let kept = received.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let _ = talk(stream, &answers, &kept).await;
            }
        });
        Self { port, received }
    }

    /// The messages, as they travelled.
    ///
    /// # Panics
    /// When a test failed while it held the list.
    pub fn received(&self) -> Vec<String> {
        self.received.lock().expect("the list").clone()
    }
}

async fn talk(
    stream: TcpStream,
    answers: &Answers,
    kept: &Mutex<Vec<String>>,
) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    write.write_all(b"220 test\r\n").await?;
    while let Some(line) = lines.next_line().await? {
        let command = line.to_ascii_uppercase();
        let answer = if command.starts_with("EHLO") {
            "250-test\r\n250 AUTH PLAIN LOGIN".to_string()
        } else if command.starts_with("AUTH") {
            answers.sign_in.clone().unwrap_or("235 welcome".to_string())
        } else if command.starts_with("RCPT") {
            answers.recipient.clone().unwrap_or("250 ok".to_string())
        } else if command == "DATA" {
            write.write_all(b"354 go on\r\n").await?;
            let mut message = String::new();
            while let Some(line) = lines.next_line().await?.filter(|l| l != ".") {
                message.push_str(&line);
                message.push('\n');
            }
            if let Ok(mut kept) = kept.lock() {
                kept.push(message);
            }
            "250 kept".to_string()
        } else {
            "250 ok".to_string()
        };
        write.write_all(format!("{answer}\r\n").as_bytes()).await?;
    }
    Ok(())
}
