# Images

- `img()` decodes untrusted bytes with no side or frame limit: only image's 512 MB per allocation, and a GIF or
  animated WebP keeps every frame at full canvas size (a 105 KB GIF declaring 5000 frames of 1000×1000 is 20 GB).
  Bytes SkyeLab didn't make (attachments, repo files, `data:` URLs in replies, page snapshots, device screenshots) go
  through ui::image_limits first: `image_limits::image(format, bytes)` for GPUI, `image_limits::decode` for our own
  re-encoders. It reads headers only (a GIF's frames by `next_frame_info`: `read_next_frame` reserves a buffer by the
  declared size before reading) and refuses SVG outright, since usvg loads `<image href>`. Draw `Refused::message()`
  in the image's place. A new path gets a bomb test built from `ui::image_bombs` (#240).
