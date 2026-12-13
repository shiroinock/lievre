//! The lievre-gpui gallery: every component in one window, and the measurements. See ../../README.md.
//!
//!   lievre-gpui-gallery [--theme system|paper|ink] [--scheme <name or .json>] [--page components|popover|diff|code|unified|split|prose|prose-long|thread|composer|table]
//!                                              LIEVRE_SCHEME overrides --scheme, as it does an app's setting
//!   lievre-gpui-gallery --page code [--file <path>] [--measure]
//!                                              the whole file in CodeView (default: a 9000-line .ts);
//!                                              --measure prints the time to the first frame and the memory, and quits
//!   lievre-gpui-gallery --page unified [--measure]
//!                                              a 9000-line diff in UnifiedDiff (one column, colored)
//!   lievre-gpui-gallery --page split [--measure]
//!                                              the same diff side by side, in SplitDiff
//!   lievre-gpui-gallery --page prose|prose-long [--measure]
//!                                              範囲を選べる Markdown の本文と、数千段落の長い本文
//!   lievre-gpui-gallery --page thread [--measure]
//!   lievre-gpui-gallery --page composer
//!   lievre-gpui-gallery --page table
//!   lievre-gpui-gallery --report               contrast and line-break report (Markdown) to stdout
//!   lievre-gpui-gallery --capture <dir>        PNGs of every page × scheme × theme (feature capture; --page で絞れる)
mod gallery;
mod measure;
mod report;
mod samples;
mod table_sample;

use gpui::{App, AppContext, Bounds, WindowAppearance, WindowBounds, WindowOptions, px, size};

use crate::gallery::{Gallery, Page};
use lievre_gpui::core::schemes;
use lievre_gpui::core::theme::{Theme, ThemeSetting};
use lievre_gpui::ui::LievreTheme;

struct Args {
    theme: ThemeSetting,
    scheme: lievre_gpui::tokens::Scheme,
    page: Option<Page>,
    report: bool,
    capture: Option<std::path::PathBuf>,
}

fn args() -> Result<Args, String> {
    let mut out = Args {
        theme: ThemeSetting::System,
        scheme: lievre_gpui::tokens::SCHEMES[0].clone(),
        page: None,
        report: false,
        capture: None,
    };
    // --scheme stands for an app's `[lievre] scheme`; LIEVRE_SCHEME overrides it (core::schemes).
    let mut scheme = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or(format!("{arg} に値が要る"));
        match arg.as_str() {
            "--theme" => {
                let v = value()?;
                out.theme = ThemeSetting::parse(&v)
                    .ok_or(format!("--theme {v} は system・paper・ink のどれか"))?;
            }
            "--scheme" => {
                scheme = Some(value()?);
            }
            "--page" => {
                out.page = Some(match value()?.as_str() {
                    "components" => Page::Components,
                    "popover" => Page::Popover,
                    "diff" => Page::Diff,
                    "code" => Page::Code,
                    "unified" => Page::Unified,
                    "split" => Page::Split,
                    "prose" => Page::Prose,
                    "prose-long" => Page::ProseLong,
                    "thread" => Page::Thread,
                    "composer" => Page::Composer,
                    "table" => Page::Table,
                    v => {
                        return Err(format!(
                            "--page {v} は components・popover・diff・code・unified・split・prose・prose-long・thread・composer・table のどれか"
                        ));
                    }
                });
            }
            "--report" => out.report = true,
            "--file" => {
                let _ = gallery::CODE_FILE.set(value()?.into());
            }
            "--measure" => measure::enable(),
            "--capture" => out.capture = Some(value()?.into()),
            "-h" | "--help" => {
                println!(
                    "{}",
                    include_str!("main.rs")
                        .lines()
                        .take_while(|l| l.starts_with("//!"))
                        .map(|l| l.trim_start_matches("//!"))
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                std::process::exit(0);
            }
            _ => return Err(format!("知らない引数 {arg}")),
        }
    }
    out.scheme = schemes::choose(scheme.as_deref());
    Ok(out)
}

fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Follows the OS appearance while open, unless the theme is fixed: the window's appearance
/// callback swaps the theme global and redraws. Colors come from the theme, so nothing is rebuilt.
fn follow_appearance(window: &mut gpui::Window, setting: ThemeSetting, _: &mut App) {
    window
        .observe_window_appearance(move |window, cx| {
            if setting == ThemeSetting::System {
                let mode = setting.resolve(is_dark(window.appearance()));
                cx.global_mut::<LievreTheme>().0.mode = mode;
                cx.refresh_windows();
            }
        })
        .detach();
}

fn main() {
    measure::start();
    let args = match args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        lievre_gpui::ui::load_fonts(cx);
        lievre_gpui::ui::code_view::init(cx);
        lievre_gpui::ui::composer::init(cx);
        lievre_gpui::ui::prose_view::init(cx);
        let mode = args.theme.resolve(is_dark(cx.window_appearance()));
        cx.set_global(LievreTheme(Theme::new(args.scheme, mode)));
        if args.report {
            report::run(cx);
            cx.quit();
            return;
        }
        if let Some(dir) = args.capture {
            capture::run(dir, args.page, cx);
            return;
        }
        let page = args.page.unwrap_or(Page::Components);
        let (w, h) = page.size();
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let setting = args.theme;
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                follow_appearance(window, setting, cx);
                cx.new(|cx| Gallery::new(page, window, cx))
            },
        )
        .expect("窓を開けない");
        cx.activate(true);
    });
}

#[cfg(feature = "capture")]
mod capture {
    use std::path::PathBuf;

    use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, point, px, size};

    use crate::gallery::{Gallery, Page};
    use lievre_gpui::core::theme::{Mode, Theme};
    use lievre_gpui::tokens::SCHEMES;
    use lievre_gpui::ui::LievreTheme;

    /// Draws each page offscreen (at -10000, -10000, never focused) and writes what the window
    /// would show with Window::render_to_image. No screen recording permission is needed.
    pub fn run(dir: PathBuf, only: Option<Page>, cx: &mut App) {
        std::fs::create_dir_all(&dir).expect("書き出し先を作れない");
        for page in [
            Page::Components,
            Page::Popover,
            Page::Diff,
            Page::Code,
            Page::Unified,
            Page::Split,
            Page::Prose,
            Page::ProseLong,
            Page::Thread,
            Page::Composer,
            Page::Table,
        ] {
            if only.is_some_and(|only| page != only) {
                continue;
            }
            let (w, h) = page.size();
            let bounds = Bounds {
                origin: point(px(-10000.0), px(-10000.0)),
                size: size(px(w), px(h)),
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                focus: false,
                show: true,
                ..Default::default()
            };
            let handle = cx
                .open_window(options, move |window, cx| {
                    cx.new(|cx| Gallery::new(page, window, cx))
                })
                .expect("窓を開けない");
            for scheme in SCHEMES {
                for mode in [Mode::Paper, Mode::Ink] {
                    cx.set_global(LievreTheme(Theme::new(scheme.clone(), mode)));
                    let any = handle.into();
                    // Lay out once so the list knows its size, then scroll and draw again.
                    cx.update_window(any, |_, window, cx| window.draw(cx).clear(cx))
                        .ok();
                    let gallery = handle.entity(cx).expect("窓が無い");
                    Gallery::scroll(&gallery, cx);
                    if let Some(code) = gallery.read(cx).code.clone() {
                        Gallery::select_sample(&code, cx);
                    }
                    Gallery::select_long_sample(&gallery, cx);
                    cx.update_window(any, |_, window, cx| {
                        window.refresh();
                        window.draw(cx).clear(cx);
                        let image = window.render_to_image().expect("書き出せない");
                        let path = dir.join(format!(
                            "{}-{}-{}.png",
                            page.name(),
                            scheme.name,
                            mode.name()
                        ));
                        image.save(&path).expect("PNG を書けない");
                        println!("{}", path.display());
                    })
                    .expect("窓が無い");
                }
            }
            handle
                .update(cx, |_, window, _| window.remove_window())
                .ok();
        }
        // Only macOS lets the gallery flip its own appearance; elsewhere the check is skipped.
        if only.is_none() && cfg!(target_os = "macos") {
            appearance(dir, cx);
        } else {
            cx.quit();
        }
    }

    /// Opens a window that follows the appearance, then flips this app's own appearance
    /// (NSApp.appearance; the OS setting is not touched) and checks the theme follows while open.
    fn appearance(dir: PathBuf, cx: &mut App) {
        use lievre_gpui::core::theme::ThemeSetting;
        let (w, h) = Page::Components.size();
        let bounds = Bounds {
            origin: point(px(-10000.0), px(-10000.0)),
            size: size(px(w), px(h)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: false,
            show: true,
            ..Default::default()
        };
        let start = crate::is_dark(cx.window_appearance());
        cx.set_global(LievreTheme(Theme::new(
            SCHEMES[0].clone(),
            ThemeSetting::System.resolve(start),
        )));
        let handle = cx
            .open_window(options, |window, cx| {
                crate::follow_appearance(window, ThemeSetting::System, cx);
                cx.new(|cx| Gallery::new(Page::Components, window, cx))
            })
            .expect("窓を開けない");
        let any: gpui::AnyWindowHandle = handle.into();
        let shot = move |name: &str, cx: &mut App| {
            let path = dir.join(name);
            cx.update_window(any, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
                window
                    .render_to_image()
                    .expect("書き出せない")
                    .save(&path)
                    .expect("PNG を書けない");
            })
            .ok();
            let mode = cx.global::<LievreTheme>().0.mode;
            println!("{}（テーマ {}）", path.display(), mode.name());
            mode
        };
        let before = shot("appearance-before.png", cx);
        set_app_dark(Some(!start));
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            cx.update(|cx| {
                let after = shot("appearance-after.png", cx);
                set_app_dark(None);
                if before == after {
                    eprintln!("外観を替えてもテーマが替わらなかった");
                    std::process::exit(1);
                }
                println!(
                    "外観の切り替え：{} → {}（開いたまま）",
                    before.name(),
                    after.name()
                );
                cx.quit();
            });
        })
        .detach();
    }

    /// NSApp.appearance = darkAqua / aqua, or nil to follow the OS again.
    #[cfg(target_os = "macos")]
    fn set_app_dark(dark: Option<bool>) {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSAppearance, NSApplication};
        use objc2_foundation::NSString;
        let mtm = MainThreadMarker::new().expect("main thread");
        let app = NSApplication::sharedApplication(mtm);
        let appearance = dark.and_then(|dark| {
            let name = NSString::from_str(if dark {
                "NSAppearanceNameDarkAqua"
            } else {
                "NSAppearanceNameAqua"
            });
            NSAppearance::appearanceNamed(&name)
        });
        app.setAppearance(appearance.as_deref());
    }

    #[cfg(not(target_os = "macos"))]
    fn set_app_dark(_: Option<bool>) {}
}

#[cfg(not(feature = "capture"))]
mod capture {
    pub fn run(_: std::path::PathBuf, _: Option<super::Page>, cx: &mut gpui::App) {
        eprintln!(
            "--capture は feature capture で作ったときだけ使える（cargo run --features capture）"
        );
        cx.quit();
    }
}
