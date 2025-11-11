use std::sync::Arc;

use gpui::{Image, ImageFormat};
use lofty::{file::TaggedFileExt, probe::Probe};
use walkdir::WalkDir;

#[derive(Clone)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub image: Arc<Image>,
    pub path: String,
}

impl std::fmt::Debug for Song {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Song")
            .field("title", &self.title)
            .field("artist", &self.artist)
            .field("image", &self.image.bytes().len())
            .field("path", &self.path)
            .finish()
    }
}

pub fn scan_songs(music_dir: &str) -> Vec<Song> {
    println!("Scanning directory: {music_dir}\n");

    let mut songs = vec![];

    for entry in WalkDir::new(music_dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| {
            e.path()
                .extension()
                .map_or(false, |ext| ext.eq_ignore_ascii_case("mp3"))
        })
    {
        let path = entry.path();
        println!("🎵 Found file: {}", path.display());

        match Probe::open(path).and_then(|p| p.read()) {
            Ok(tagged_file) => {
                // 尝试获取标签
                if let Some(tag) = tagged_file.primary_tag() {
                    if let Some(title) = tag.get_string(&lofty::prelude::ItemKey::TrackTitle) {
                        println!("  标题: {}", title);
                    }
                    if let Some(artist) = tag.get_string(&lofty::prelude::ItemKey::TrackArtist) {
                        println!("  艺术家: {}", artist);
                    }
                    if let Some(album) = tag.get_string(&lofty::prelude::ItemKey::AlbumTitle) {
                        println!("  专辑: {}", album);
                    }

                    let title = tag
                        .get_string(&lofty::prelude::ItemKey::TrackTitle)
                        .unwrap_or(path.file_name().unwrap_or_default().to_str().unwrap_or_default());
                    let artist = tag
                        .get_string(&lofty::prelude::ItemKey::TrackArtist)
                        .unwrap_or("Unknown");
                    let mut cover_img = Image::empty();

                    // 尝试提取封面图片
                    for picture in tag.pictures() {
                        println!(
                            "  ✅ 找到封面 ({} bytes, {:?})",
                            picture.data().len(),
                            picture.mime_type()
                        );

                        let raw = picture.data();
                        let vec_raw = Vec::from(raw);
                        let image_format = match picture
                            .mime_type()
                            .unwrap_or(&lofty::picture::MimeType::Png)
                        {
                            lofty::picture::MimeType::Png => ImageFormat::Png,
                            lofty::picture::MimeType::Jpeg => ImageFormat::Jpeg,
                            lofty::picture::MimeType::Tiff => ImageFormat::Tiff,
                            lofty::picture::MimeType::Bmp => ImageFormat::Bmp,
                            lofty::picture::MimeType::Gif => ImageFormat::Gif,
                            lofty::picture::MimeType::Unknown(_) => ImageFormat::Webp,
                            _ => todo!(),
                        };

                        cover_img = Image::from_bytes(image_format, vec_raw);

                        break;
                    }

                    let song = Song {
                        title: title.to_string(),
                        artist: artist.to_string(),
                        image: Arc::new(cover_img),
                        path: path.to_str().unwrap().to_string(),
                    };

                    println!("Append song: {:?}", song.title);
                    songs.push(song);
                }
            }
            Err(err) => {
                eprintln!("  ❌ 读取元数据失败: {err}");
            }
        }
    }

    // songs.remove(0);    // TODO: 不知道为甚多出来一个空的 Song
    // println!("{:#?}", songs);

    songs
}
