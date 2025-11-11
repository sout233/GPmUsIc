mod audio_engine;
mod decode;
mod event;
mod song;
mod time;

use anyhow::anyhow;
use gpui::*;
use gpui_component::{
    Icon, IconName, Root, StyledExt, TitleBar, box_shadow, h_flex, label::Label,
    progress::Progress, theme::*, v_flex,
};
use once_cell::sync::Lazy;
use rust_embed::Embed;
use std::{borrow::Cow, time::Duration};

use crate::{audio_engine::AudioEngine, song::Song};

type ArcLocky<T> = std::sync::Arc<std::sync::Mutex<T>>;

static AUDIO_ENGINE: Lazy<ArcLocky<AudioEngine>> =
    Lazy::new(|| ArcLocky::new(AudioEngine::new().into()));

#[derive(Embed)]
#[folder = "./assets"]
#[include = "icons/**/*.svg"]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }

        Self::get(path)
            .map(|f| Some(f.data))
            .ok_or_else(|| anyhow!("could not find asset at path \"{path}\""))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter_map(|p| p.starts_with(path).then(|| p.into()))
            .collect())
    }
}

pub struct MainView {
    songs: Vec<Song>,
}

pub struct Change {
    i: usize,
}

impl EventEmitter<Change> for MainView {}

pub struct SomeState {
    current_song: Option<u32>,
    lighter_color: Hsla,
    current_song_duration: f64,
}

impl Global for SomeState {}

impl MainView {
    fn play_song(&mut self, _event: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let some_state = cx.global::<SomeState>();
        let current_song = some_state.current_song.unwrap_or(0);
        let song: &Song = self.songs.get(current_song as usize).unwrap();
        let path = song.path.clone();
        let image = song.image.clone();

        println!("state done, playing song: {}", path);

        let p = path.clone();
        cx.background_executor()
            .spawn(async move {
                audio_engine::load_audio_ext(&p, true);
            })
            .detach();

        let duration = decode::get_audio_duration(&path).unwrap_or(0.0);
        println!("duration: {}", duration);

        let image_raw = image.bytes();
        let image_format = match image.format() {
            ImageFormat::Png => color_thief::ColorFormat::Rgba,
            _ => color_thief::ColorFormat::Rgb,
        };

        let a = color_thief::get_palette(image_raw, image_format, 8, 2).unwrap_or_default();
        let ext_rgb = a.first().unwrap();
        let mut rgba = Rgba::default();
        let rgb255_to_norm = |c: u8| (c as f32) / 255.0;
        rgba.a = 1.0;
        rgba.r = rgb255_to_norm(ext_rgb.r);
        rgba.g = rgb255_to_norm(ext_rgb.g);
        rgba.b = rgb255_to_norm(ext_rgb.b);

        let hsla = Hsla::from(rgba);

        println!("shadow color hsla: {:?}", hsla);

        cx.update_global::<SomeState, _>(|some_state, _app| {
            some_state.lighter_color = hsla.invert().saturation(0.5).lighten(0.4);
        });

        cx.update_global::<SomeState, _>(|some_state, _app| {
            some_state.current_song_duration = duration;
        });

        cx.notify();
    }
}

impl Render for MainView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .child(
                // Render custom title bar on top of Root view.
                TitleBar::new().child(
                    h_flex().w_full().pr_2().child(
                        Label::new("Omg it is GPUI!")
                            .text_size(px(12.0))
                            .font_bold()
                            .opacity(0.8),
                    ),
                ),
            )
            .child(Label::new("Library").text_2xl().font_bold().ml_10().my_4())
            .child({
                let len = self.songs.len();
                let songs = self.songs.clone();
                let _wtf = Self::play_song;

                uniform_list(
                    "entries",
                    len,
                    cx.processor(move |_this, range, _window, uni_cx| {
                        let mut items = Vec::new();
                        for ix in range {
                            let item: u32 = ix as u32 + 1 - 1;
                            let song: &Song = songs.get(ix).unwrap();
                            let title = &song.title;
                            let artist = &song.artist;
                            let image = song.image.clone();

                            items.push(
                                div().py_1().child(
                                    h_flex()
                                        .id(ix)
                                        .bg(transparent_black())
                                        .rounded_sm()
                                        .p_2()
                                        .w_full()
                                        .h_16()
                                        .shadow_2xl()
                                        // .shadow(vec![BoxShadow {
                                        //     color: white().alpha(0.5),
                                        //     offset: point(px(0.5), px(0.0)),
                                        //     blur_radius: px(10.0),
                                        //     spread_radius: px(0.0),
                                        // }])
                                        .cursor_pointer()
                                        .on_click(move |_event, _window, cx| {
                                            println!("clicked Item {item:?}");
                                            let some_state = cx.global_mut::<SomeState>();
                                            some_state.current_song = Some(item);

                                            // cx.listener(Self::set_current_song(&self, i);)
                                        })
                                        .on_click(uni_cx.listener(Self::play_song))
                                        .child({
                                            // let path = std::path::Path::new(r"C:\Users\sout\Pictures\4fd85cc6-d0b9-4b3e-97b4-15a70bce9653.png").to_path_buf();
                                            img(image)
                                                .h_12()
                                                .w_12()
                                                .rounded_lg()
                                                .block()
                                                .bg(gray_900())
                                        })
                                        .child(
                                            v_flex()
                                                .child(Label::new(title).font_bold())
                                                .child(
                                                    Label::new(artist)
                                                        .opacity(0.8)
                                                        .text_size(px(12.0)),
                                                )
                                                .ml_2(),
                                        )
                                        .hover(|this| this.bg(gray_900()))
                                        .with_animation(
                                            ix,
                                            Animation::new(Duration::from_millis(500))
                                                .with_easing(bounce(ease_in_out)),
                                            |div, delta| div.top(px(delta * 10.0)),
                                        )
                                        .with_animation(
                                            ix,
                                            Animation::new(Duration::from_millis(500)),
                                            |div, delta| {
                                                div.map_element(|x| x.opacity(delta * 1.0))
                                            },
                                        ),
                                ),
                            );
                        }
                        items
                    }),
                )
                .px(px(30.0))
                .w_full()
                .h_full()
            })
            .child({
                let some_state = cx.global::<SomeState>();
                let current_song = some_state.current_song.unwrap_or(0);
                let song: &Song = self.songs.get(current_song as usize).unwrap();
                let title = &song.title;
                let artist = &song.artist;
                let image = song.image.clone();
                let shadow_color = some_state.lighter_color;

                div()
                    .w_full()
                    .h_24()
                    .grid()
                    .grid_cols(3)
                    .border_t_1()
                    .border_color(gpui::white().alpha(0.2))
                    .items_center()
                    .child(
                        h_flex()
                            .w_full()
                            .h_full()
                            .col_span(1)
                            .child(
                                div().bg(gray_900()).ml_3().child(
                                    img(image)
                                        .w_12()
                                        .h_12()
                                        .rounded_lg()
                                        .shadow(vec![box_shadow(
                                            -10.,
                                            -10.,
                                            100.,
                                            20.,
                                            shadow_color,
                                        )])
                                        .overflow_hidden(),
                                ),
                            )
                            .child(
                                v_flex()
                                    .child(Label::new(title).font_bold())
                                    .child(Label::new(artist).text_size(px(12.0)).opacity(0.8))
                                    .ml_3(),
                            ),
                    )
                    .child({
                        let lock = audio_engine::GLOBAL_PROGRESS.read().unwrap();
                        let progress = *lock * 100.0;

                        let some_state = cx.global::<SomeState>();
                        let current_song_duration = some_state.current_song_duration;

                        let current_time = progress as f64 * current_song_duration / 100.0;

                        let current_time_str = time::format_time(current_time);
                        let duration_str = time::format_time(current_song_duration);

                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            // .gap_3()
                            // .bg(red_800())
                            .w_full()
                            .h_full()
                            .col_span(1)
                            .child(
                                h_flex()
                                    .gap_3()
                                    .items_center()
                                    .child(
                                        Icon::empty()
                                            .path("icons/si_Play_previous-fill.svg")
                                            .size_4(),
                                    )
                                    .child(Icon::empty().path("icons/si_Pause-fill.svg").size_5())
                                    .child(
                                        Icon::empty().path("icons/si_Play_next-fill.svg").size_4(),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .child(
                                                Label::new(current_time_str)
                                                    .text_size(px(12.0))
                                                    .opacity(0.8),
                                            )
                                            .child(
                                                Label::new(duration_str)
                                                    .text_size(px(12.0))
                                                    .opacity(0.8),
                                            ),
                                    )
                                    .child(Progress::new().value(progress).w_56().h(px(2.4))),
                            )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .w_full()
                            .h_full()
                            .col_span(1)
                            .child(Icon::new(IconName::Menu).size_5().mr_5()),
                    )
            })
    }
}

fn main() {
    let app = Application::new().with_assets(Assets);

    // audio_engine::load_audio(
    //     r"C:\Users\sout\Music\#596ab8 雄之助 初音ミク 水槽 - Payload (feat. 初音ミク & 水槽).mp3",
    // );

    {
        let mut lock = AUDIO_ENGINE.lock().unwrap();
        lock.run();
    }

    app.run(move |cx| {
        gpui_component::init(cx);

        SomeState::set_global(
            cx,
            SomeState {
                current_song: None,
                lighter_color: green_200(),
                current_song_duration: 0.0,
            },
        );

        cx.spawn(async move |cx| {
            let window_options = WindowOptions {
                // Setup GPUI to use custom title bar
                titlebar: Some(TitleBar::title_bar_options()),
                ..Default::default()
            };

            let music_dir = r"C:\Users\sout\Music\"; // 目标目录
            let songs = song::scan_songs(music_dir);

            cx.open_window(window_options, |window, cx| {
                let view = cx.new(|_| MainView { songs });

                view.update(cx, |_main_view, cx| {
                    cx.background_executor()
                        .spawn(async move {
                            loop {
                                // println!("update!");
                                // thread::sleep(Duration::from_millis(1000));
                            }
                        })
                        .detach();
                });

                let _subscribe = cx
                    .subscribe(&view, |subscriber, _event, cx| {
                        // subscriber.current_song.lock().unwrap().clone()
                        subscriber.update(cx, |_c, _t| {})
                    })
                    .detach();

                cx.new(|cx| Root::new(view.into(), window, cx))
            })?;

            println!("GPUI is running!");
            Ok::<_, anyhow::Error>(())
        })
        .detach();
    });
}
