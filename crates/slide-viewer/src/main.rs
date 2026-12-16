//! Universal presentation player binary (`slide-viewer`) with a sleek GPUI launcher.
#![allow(
    missing_docs,
    clippy::pedantic,
    clippy::nursery,
    clippy::single_call_fn,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use clap::Parser;
use gpui::AppContext as _;
use slide_core::compiler::SlideCompiler;
use slide_core::model::SlideDeck;
use slide_core::package::read_package_metadata;
use slide_core::package::unpack_deck_and_assets;
use slide_core::package::unpack_deck_and_assets_from_bytes;
use slide_player::SlideApp;
use slide_player::hud::HudTheme;
use std::io::IsTerminal as _;
use std::path::Path;
use std::path::PathBuf;

/// Embedded reference presentation package (`examples/geek-presentation`) with all assets (audio, charts, SVG)
const EMBEDDED_GEEK_DEMO: &[u8] = include_bytes!("../assets/geek_demo.slide");

pub mod gui;
mod installer;
pub mod theme;

use installer::install_viewer_to_system;

#[derive(Parser, Debug)]
#[command(
    name = "slide-viewer",
    bin_name = "slide-viewer",
    version,
    about = "Universal standalone presentation player and viewer for cargo-slide packages (.slide) and decks"
)]
struct Args {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Path to .slide package file, .typ source file, or deck.json (optional)
    file: Option<PathBuf>,

    /// Default transition animation (fade, zoom, slide-left, slide-right, slide-up, slide-down, wipe-left, wipe-right, iris, glitch, cube, particles, cut)
    #[arg(short, long, default_value = "fade")]
    animation: String,

    /// Start directly in fullscreen mode
    #[arg(long)]
    fullscreen: bool,

    /// Start presentation player with light HUD theme
    #[arg(long)]
    light: bool,

    /// Kiosk unattended loop interval in seconds (e.g. --kiosk 10)
    #[arg(long)]
    kiosk: Option<u64>,

    /// Run built-in Geek Demo showcase presentation
    #[arg(long)]
    demo: bool,

    /// User PIN for decrypting PIV-protected presentation
    #[arg(long)]
    pin: Option<String>,

    /// Passphrase or recovery mnemonic for decrypting presentation
    #[arg(long, alias = "secret")]
    passphrase: Option<String>,
}

#[derive(clap::Subcommand, Debug)]
enum Commands {
    /// Install slide-viewer binary to system and register .slide file associations
    Install,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    if let Some(Commands::Install) = args.command {
        match install_viewer_to_system() {
            | Ok(msg) => {
                println!("[OK] {msg}");
                return Ok(());
            },
            | Err(e) => {
                eprintln!("[ERR] Failed to install slide-viewer: {e}");
                std::process::exit(1);
            },
        }
    }

    let hud_theme = if args.light {
        Some(HudTheme::Light)
    } else {
        None
    };

    if args.demo {
        launch_builtin_demo(&args.animation, args.fullscreen, hud_theme, args.kiosk)?;
        return Ok(());
    }

    if let Some(ref file_path) = args.file {
        if file_path.exists() {
            let resolved = if file_path.is_dir() {
                slide_core::compiler::resolve_presentation_target(file_path)?
            } else {
                file_path.clone()
            };
            play_presentation_file(
                &resolved,
                &args.animation,
                args.fullscreen,
                hud_theme,
                args.kiosk,
                args.pin.as_deref(),
                args.passphrase.as_deref(),
            )?;
            return Ok(());
        }
        eprintln!(
            "Error: Specified file does not exist: {}",
            file_path.display()
        );
    }

    // No file provided or file not found -> Launch the sleek GPUI Viewer GUI Launcher
    run_launcher_gui(args.animation, args.fullscreen)?;

    Ok(())
}

/// Run the interactive GPUI launcher application
fn run_launcher_gui(
    animation: String,
    fullscreen: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    gpui_platform::application()
        .with_assets(gpui_kit_assets::AllAssets)
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(move |cx: &mut gpui::App| {
            gpui_component::init(cx);
            crate::theme::sync_viewer_component_theme(crate::theme::ViewerTheme::Dark, cx);
            let bounds =
                gpui::Bounds::centered(None, gpui::size(gpui::px(1180.0), gpui::px(780.0)), cx);
            let opening = cx.open_window(
                gpui::WindowOptions {
                    window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                    window_min_size: Some(gpui::size(gpui::px(900.0), gpui::px(620.0))),
                    ..gpui_component::TitleBar::window_options()
                },
                {
                    let animation = animation.clone();
                    move |window, cx| {
                        let view = cx.new(|cx| {
                            gui::ViewerLauncherView::new(window, cx, animation.clone(), fullscreen)
                        });
                        cx.new(|cx| gpui_component::Root::new(view, window, cx))
                    }
                },
            );
            cx.spawn(async move |_| {
                let _ = opening.await;
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

/// Load and play any presentation format (.slide package, .typ source, or deck.json)
pub fn play_presentation_file(
    raw_path: &Path,
    animation: &str,
    fullscreen: bool,
    hud_theme: Option<HudTheme>,
    kiosk: Option<u64>,
    pin: Option<&str>,
    passphrase: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let resolved_owned;
    let path = if raw_path.is_dir() {
        resolved_owned = slide_core::compiler::resolve_presentation_target(raw_path)?;
        resolved_owned.as_path()
    } else {
        raw_path
    };
    save_recent_viewer_file(path);
    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("");

    let is_encrypted = slide_core::package::is_encrypted_package_file(path);
    let mut in_memory_asset_store = None;

    let (deck, source_dir) = if is_encrypted {
        use slide_core::security::AuthMode;
        use slide_core::security::EncryptedSlideContainer;
        use slide_core::security::PivManager;
        use slide_core::security::prompt_pin_if_needed;
        use slide_core::security::read_masked_secret;

        let bytes = std::fs::read(path)?;
        let container = EncryptedSlideContainer::parse(&bytes)?;

        let (d, store) = match container.header.auth_mode {
            | AuthMode::Passphrase | AuthMode::Mnemonic => {
                let max_attempts = 3;
                let mut last_err = None;
                let mut decrypted = None;

                let mut initial_secret = if let Some(p) = passphrase {
                    Some(slide_core::security::Zeroizing::new(p.to_string()))
                } else if let Ok(env_pass) =
                    std::env::var("SLIDE_PASSPHRASE").or_else(|_| std::env::var("SLIDE_SECRET"))
                {
                    Some(slide_core::security::Zeroizing::new(env_pass))
                } else {
                    None
                };

                for attempt in 0..max_attempts {
                    let secret: slide_core::security::Zeroizing<String> = if let Some(s) =
                        initial_secret.take()
                    {
                        s
                    } else {
                        let attempts_left = max_attempts - attempt;
                        let is_mnemonic = container.header.auth_mode == AuthMode::Mnemonic;
                        let title = if attempt == 0 {
                            "Cargo Slide - Presentation Decryption"
                        } else {
                            "Authentication Failed - Please Re-enter"
                        };
                        let gui_subtitle = if attempt == 0 {
                            if is_mnemonic {
                                "Enter 12/24-word BIP-39 recovery mnemonic:".to_string()
                            } else {
                                "Enter passphrase to decrypt presentation:".to_string()
                            }
                        } else if is_mnemonic {
                            format!(
                                "Incorrect mnemonic ({attempts_left} attempts remaining). Please re-enter:"
                            )
                        } else {
                            format!(
                                "Incorrect passphrase ({attempts_left} attempts remaining). Please re-enter:"
                            )
                        };

                        if let Some(gui_secret) = slide_player::prompt_pin_gui(title, &gui_subtitle)
                        {
                            gui_secret
                        } else if std::io::stdin().is_terminal() {
                            let term_prompt = if attempt == 0 {
                                if is_mnemonic {
                                    "Enter 12/24-word recovery mnemonic: ".to_string()
                                } else {
                                    "Enter passphrase: ".to_string()
                                }
                            } else if is_mnemonic {
                                format!(
                                    "\x1b[33mIncorrect mnemonic ({attempts_left} attempts remaining). Please re-enter:\x1b[0m "
                                )
                            } else {
                                format!(
                                    "\x1b[33mIncorrect passphrase ({attempts_left} attempts remaining). Please re-enter:\x1b[0m "
                                )
                            };
                            read_masked_secret(&term_prompt)?
                        } else {
                            break;
                        }
                    };

                    match container.decrypt_with_secret(&secret) {
                        | Ok(res) => {
                            decrypted = Some(res);
                            break;
                        },
                        | Err(e) => {
                            last_err = Some(e);
                            if attempt + 1 < max_attempts {
                                eprintln!(
                                    "[WARNING] Authentication failed. Please try again ({} attempts remaining).",
                                    max_attempts - 1 - attempt
                                );
                            }
                        },
                    }
                }

                decrypted.ok_or_else(|| {
                    last_err.unwrap_or_else(|| {
                        slide_core::error::SlideError::Crypto(
                            "Authentication canceled or retries exhausted".to_string(),
                        )
                    })
                })?
            },
            | AuthMode::Piv => {
                let mut card = PivManager::acquire_card(pin)?;
                if !card.is_authenticated() && pin.is_none() {
                    let max_attempts = 3;
                    for attempt in 0..max_attempts {
                        let attempts_left = match card.check_pin_status() {
                            | Ok(slide_core::security::piv::PinStatus::NotVerified {
                                tries_remaining,
                            }) => (tries_remaining as usize).min(max_attempts - attempt),
                            | _ => max_attempts - attempt,
                        };
                        let title = if attempt == 0 {
                            "Cargo Slide - YubiKey PIV Authentication"
                        } else {
                            "PIN Verification Failed - Please Re-enter"
                        };
                        let subtitle = if attempt == 0 {
                            format!(
                                "Enter 6-8 digit User PIN to decrypt presentation ({attempts_left} attempts remaining):"
                            )
                        } else {
                            format!(
                                "Incorrect PIN ({attempts_left} attempts remaining). Please re-enter:"
                            )
                        };

                        if let Some(gui_pin) = slide_player::prompt_pin_gui(title, &subtitle) {
                            match card.verify_pin(&gui_pin) {
                                | Ok(()) => break,
                                | Err(e) => {
                                    if attempt + 1 == max_attempts {
                                        return Err(e.into());
                                    }
                                    eprintln!("[WARNING] Incorrect PIN. Please try again.");
                                },
                            }
                        } else {
                            break;
                        }
                    }
                }
                prompt_pin_if_needed(card.as_mut(), pin)?;
                container.decrypt_in_memory(card.as_mut(), None)?
            },
        };

        in_memory_asset_store = Some(store);
        (d, None)
    } else {
        match extension.to_lowercase().as_str() {
            | "slide" => {
                let (d, cache) = unpack_deck_and_assets(path)?;
                (d, Some(cache))
            },
            | "json" => {
                let content = std::fs::read_to_string(path)?;
                let d: SlideDeck = serde_json::from_str(&content)?;
                let parent = path.parent().map(Path::to_path_buf);
                (d, parent)
            },
            | "typ" => {
                let compiler = SlideCompiler::new()?;
                let d = compiler.compile_file(path)?;
                let parent = path.parent().map(Path::to_path_buf);
                (d, parent)
            },
            | _ => {
                if let Ok((d, cache)) = unpack_deck_and_assets(path) {
                    (d, Some(cache))
                } else {
                    let compiler = SlideCompiler::new()?;
                    let d = compiler.compile_file(path)?;
                    let parent = path.parent().map(Path::to_path_buf);
                    (d, parent)
                }
            },
        }
    };

    let mut app = SlideApp::from_deck(deck)
        .default_animation(animation)
        .fullscreen(fullscreen);

    if let Some(theme) = hud_theme {
        app = app.hud_theme(theme);
    }

    if let Some(store) = in_memory_asset_store {
        app = app.asset_store(store);
    }

    if let Some(kiosk_secs) = kiosk {
        app = app.kiosk_interval(kiosk_secs);
    }

    if let Some(ref dir) = source_dir {
        app = app.source_file(dir);
    }

    app.run()?;
    Ok(())
}

/// Launch the built-in reference showcase presentation (`examples/geek-presentation`)
pub fn launch_builtin_demo(
    animation: &str,
    fullscreen: bool,
    hud_theme: Option<HudTheme>,
    kiosk: Option<u64>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (deck, cache_dir) =
        unpack_deck_and_assets_from_bytes(EMBEDDED_GEEK_DEMO, "geek_showcase_demo")?;
    let mut app = SlideApp::from_deck(deck)
        .source_file(&cache_dir)
        .default_animation(animation)
        .fullscreen(fullscreen);

    if let Some(theme) = hud_theme {
        app = app.hud_theme(theme);
    }

    if let Some(kiosk_secs) = kiosk {
        app = app.kiosk_interval(kiosk_secs);
    }

    app.run()?;
    Ok(())
}

/// Discovered presentation entry in current directory or recent history
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SlideFileEntry {
    pub path: PathBuf,
    pub name: String,
    pub size_str: String,
    pub title: String,
    pub slides_count: usize,
    pub is_slide_pkg: bool,
    pub is_favorite: bool,
    pub aspect_ratio: Option<String>,
    pub has_notes: bool,
    pub author: Option<String>,
}

/// Helper to get cargo-slide viewer configuration directory
pub fn get_viewer_config_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
        .map(|h| PathBuf::from(h).join(".config").join("cargo-slide"))
}

/// Load recent presentations from configuration
pub fn load_recent_viewer_files() -> Vec<String> {
    if let Some(dir) = get_viewer_config_dir() {
        let path = dir.join("recent_viewer.json");
        if path.is_file()
            && let Ok(content) = std::fs::read_to_string(&path)
            && let Ok(list) = serde_json::from_str::<Vec<String>>(&content)
        {
            return list;
        }
    }
    Vec::new()
}

/// Save recent presentation to configuration
pub fn save_recent_viewer_file(file_path: &Path) {
    let mut recents = load_recent_viewer_files();
    let canonical = file_path.canonicalize().unwrap_or_else(|_| {
        if file_path.is_absolute() {
            file_path.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(file_path)
        }
    });
    let s = canonical.to_string_lossy().to_string();
    recents.retain(|p| p != &s);
    recents.insert(0, s);
    if recents.len() > 20 {
        recents.truncate(20);
    }
    if let Some(dir) = get_viewer_config_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("recent_viewer.json");
        if let Ok(json) = serde_json::to_string_pretty(&recents) {
            let _ = std::fs::write(path, json);
        }
    }
}

/// Load favorite presentation paths from configuration
pub fn load_favorite_files() -> Vec<String> {
    if let Some(dir) = get_viewer_config_dir() {
        let path = dir.join("favorites_viewer.json");
        if path.is_file()
            && let Ok(content) = std::fs::read_to_string(&path)
            && let Ok(list) = serde_json::from_str::<Vec<String>>(&content)
        {
            return list;
        }
    }
    Vec::new()
}

/// Toggle favorite status of a presentation file
pub fn toggle_favorite_file(file_path: &Path) -> bool {
    let mut favs = load_favorite_files();
    let s = file_path.to_string_lossy().to_string();
    let is_fav = if favs.contains(&s) {
        favs.retain(|p| p != &s);
        false
    } else {
        favs.push(s);
        true
    };
    if let Some(dir) = get_viewer_config_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("favorites_viewer.json");
        if let Ok(json) = serde_json::to_string_pretty(&favs) {
            let _ = std::fs::write(path, json);
        }
    }
    is_fav
}

/// Scan current directory and recent history for presentation files
pub fn scan_local_presentations() -> Vec<SlideFileEntry> {
    let mut entries = Vec::new();
    let favorites = load_favorite_files();

    if let Ok(cwd) = std::env::current_dir() {
        if let Ok(dir_entries) = std::fs::read_dir(&cwd) {
            for entry in dir_entries.flatten() {
                let p = entry.path();
                if p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("slide"))
                {
                    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    let size_str = format!("{:.1} KB", size as f64 / 1024.0);
                    let (title, total_slides, aspect_ratio, has_notes, author) =
                        read_package_metadata(&p)
                            .map(|m| {
                                (
                                    m.title,
                                    m.total_slides,
                                    m.aspect_ratio,
                                    m.has_notes,
                                    m.author,
                                )
                            })
                            .unwrap_or_else(|_| {
                                (
                                    p.file_stem()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_default(),
                                    0,
                                    Some("16:9".to_string()),
                                    false,
                                    None,
                                )
                            });

                    let p_str = p.to_string_lossy().to_string();
                    let is_favorite = favorites.contains(&p_str);

                    entries.push(SlideFileEntry {
                        name: p
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                        path: p,
                        size_str,
                        title,
                        slides_count: total_slides,
                        is_slide_pkg: true,
                        is_favorite,
                        aspect_ratio,
                        has_notes,
                        author,
                    });
                }
            }
        }

        // Also check presentation Typst entrypoints in current directory (smart multi-file detection)
        let mut typ_candidates: Vec<PathBuf> = [
            "slides.typ",
            "main.typ",
            "presentation.typ",
            "index.typ",
            "deck.typ",
        ]
        .iter()
        .map(|n| cwd.join(n))
        .filter(|p| p.is_file())
        .collect();
        if typ_candidates.is_empty()
            && let Ok(ep) = slide_core::modules::resolve_presentation_entrypoint(&cwd)
            && ep.extension().and_then(|e| e.to_str()) == Some("typ")
        {
            typ_candidates.push(ep);
        }
        for typ_candidate in typ_candidates {
            if !entries.iter().any(|e| e.path == typ_candidate) {
                let typ_name = typ_candidate
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("slides.typ")
                    .to_string();
                let mod_count = slide_core::modules::ModuleGraph::discover(&typ_candidate)
                    .modules
                    .len();
                let size = std::fs::metadata(&typ_candidate)
                    .map(|m| m.len())
                    .unwrap_or(0);
                let size_str = format!("{:.1} KB", size as f64 / 1024.0);
                let p_str = typ_candidate.to_string_lossy().to_string();
                let is_favorite = favorites.contains(&p_str);
                let title = if mod_count > 0 {
                    format!("Local Typst Slides ({typ_name} · +{mod_count} modules)")
                } else {
                    format!("Local Typst Slides ({typ_name})")
                };
                entries.push(SlideFileEntry {
                    name: typ_name,
                    path: typ_candidate,
                    size_str,
                    title,
                    slides_count: 0,
                    is_slide_pkg: false,
                    is_favorite,
                    aspect_ratio: Some("16:9".to_string()),
                    has_notes: false,
                    author: None,
                });
            }
        }
    }

    // Also bring in recent presentations that exist on disk
    for recent_path_str in load_recent_viewer_files() {
        let p = PathBuf::from(&recent_path_str);
        if p.exists() && !entries.iter().any(|e| e.path == p) {
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let size_str = format!("{:.1} KB", size as f64 / 1024.0);
            let is_favorite = favorites.contains(&recent_path_str);

            if p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("slide"))
            {
                let (title, total_slides, aspect_ratio, has_notes, author) =
                    read_package_metadata(&p)
                        .map(|m| {
                            (
                                m.title,
                                m.total_slides,
                                m.aspect_ratio,
                                m.has_notes,
                                m.author,
                            )
                        })
                        .unwrap_or_else(|_| {
                            (
                                p.file_stem()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default(),
                                0,
                                Some("16:9".to_string()),
                                false,
                                None,
                            )
                        });

                entries.push(SlideFileEntry {
                    name: p
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    path: p,
                    size_str,
                    title,
                    slides_count: total_slides,
                    is_slide_pkg: true,
                    is_favorite,
                    aspect_ratio,
                    has_notes,
                    author,
                });
            } else if p
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("typ"))
            {
                entries.push(SlideFileEntry {
                    name: p
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    path: p.clone(),
                    size_str,
                    title: format!(
                        "Recent Typst: {}",
                        p.file_stem().unwrap_or_default().to_string_lossy()
                    ),
                    slides_count: 0,
                    is_slide_pkg: false,
                    is_favorite,
                    aspect_ratio: Some("16:9".to_string()),
                    has_notes: false,
                    author: None,
                });
            }
        }
    }

    entries
}
