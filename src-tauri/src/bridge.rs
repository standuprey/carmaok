use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

static PORT: OnceLock<u16> = OnceLock::new();

const PAGE: &str = r##"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
html, body { margin: 0; width: 100%; height: 100%; overflow: hidden; background: #000; }
#player { position: absolute; inset: 0; width: 100%; height: 100%; }
#player iframe { width: 100%; height: 100%; border: 0; }
</style>
</head>
<body>
<div id="player"></div>
<script>
var params = new URLSearchParams(location.search);
var videoId = params.get("video") || "";
var player = null;
var wantPlay = true;
var lastTime = 0;
function killCaptions() {
  if (!player) return;
  try { if (player.unloadModule) player.unloadModule("captions"); } catch (e) {}
  try { if (player.setOption) player.setOption("captions", "track", {}); } catch (e) {}
}
function ready() { return player && typeof player.playVideo === "function"; }
window.onYouTubeIframeAPIReady = function () {
  player = new YT.Player("player", {
    videoId: videoId,
    playerVars: {
      autoplay: 1,
      mute: 1,
      controls: 0,
      rel: 0,
      playsinline: 1,
      iv_load_policy: 3,
      disablekb: 1,
      cc_load_policy: 0,
      origin: location.origin
    },
    events: {
      onReady: function (event) {
        var target = event.target;
        target.mute();
        killCaptions();
        setTimeout(killCaptions, 500);
        setTimeout(killCaptions, 2000);
        if (lastTime > 0) try { target.seekTo(lastTime, true); } catch (e) {}
        if (wantPlay) target.playVideo();
      },
      onStateChange: function (event) {
        if (event.data === 1) {
          killCaptions();
          setTimeout(killCaptions, 500);
        }
      }
    }
  });
};
window.addEventListener("message", function (event) {
  var data = event.data;
  if (!data || typeof data !== "object" || data.carmaoke !== true) return;
  if (data.action === "play") {
    wantPlay = true;
    if (ready()) { player.mute(); player.playVideo(); }
  } else if (data.action === "pause") {
    wantPlay = false;
    if (ready()) player.pauseVideo();
  } else if (data.action === "seek") {
    lastTime = Number(data.time) || 0;
    if (ready()) player.seekTo(lastTime, true);
  } else if (data.action === "sync") {
    lastTime = Number(data.time) || 0;
    if (ready()) {
      try {
        var current = player.getCurrentTime();
        if (Math.abs(current - lastTime) > 0.75) player.seekTo(lastTime, true);
      } catch (e) {}
    }
  } else if (data.action === "mute") {
    if (ready()) player.mute();
  }
});
</script>
<script src="https://www.youtube.com/iframe_api"></script>
</body>
</html>
"##;

pub fn start() -> Result<u16, String> {
    if let Some(port) = PORT.get() {
        return Ok(*port);
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|err| format!("Could not start YouTube bridge: {err}"))?;
    let port = listener
        .local_addr()
        .map_err(|err| format!("Could not start YouTube bridge: {err}"))?
        .port();
    let _ = PORT.set(port);
    thread::Builder::new()
        .name("youtube-bridge".to_string())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = handle(stream);
            }
        })
        .map_err(|err| format!("Could not start YouTube bridge: {err}"))?;
    Ok(port)
}

pub fn port() -> u16 {
    PORT.get().copied().unwrap_or(0)
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let mut buf = [0u8; 2048];
    let read = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..read]);
    let target = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");
    let (status, body, content_type) = if target == "/" || target.starts_with("/player") {
        ("200 OK", PAGE, "text/html; charset=utf-8")
    } else {
        ("404 Not Found", "not found", "text/plain; charset=utf-8")
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: strict-origin-when-cross-origin\r\nConnection: close\r\n\r\n{body}",
        body.as_bytes().len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_page_with_youtube_api() {
        let port = start().unwrap();
        assert!(port > 0);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"GET /player?video=abc123 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.contains("200 OK"), "{response}");
        assert!(response.contains("https://www.youtube.com/iframe_api"));
    }
}
