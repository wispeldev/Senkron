#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use senkron_desktop::icon::render_senkron_rgba;
use senkron_desktop::network::{default_udp_port, SyncEngine, UiEvent};
use senkron_desktop::protocol::{PAIR_TTL_MS, WS_SERVER_PORT};
use senkron_desktop::service::{
    install_and_start_service, run_windows_service_dispatcher, stop_and_uninstall_service,
};
use senkron_desktop::store::NoteStore;
use senkron_desktop::ui::{ClipboardBridge, SenkronApp};
use std::path::PathBuf;
use tokio::sync::mpsc;

#[cfg(windows)]
fn attach_parent_console_if_needed() {
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    extern "system" {
        fn AttachConsole(dwProcessId: u32) -> i32;
    }
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console_if_needed() {}

#[derive(Debug, PartialEq, Eq)]
struct CliArgs {
    headless: bool,
    minimized: bool,
    service: bool,
    install_service: bool,
    uninstall_service: bool,
    log_pairing_for_test: bool,
    auto_accept_files: bool,
    data_dir: Option<PathBuf>,
}

fn parse_args_from<I, S>(args: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut headless = false;
    let mut minimized = false;
    let mut service = false;
    let mut install_service = false;
    let mut uninstall_service = false;
    let mut log_pairing_for_test = false;
    let mut auto_accept_files = true;
    let mut data_dir = None;
    let mut iter = args.into_iter().map(Into::into);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--headless" => headless = true,
            "--minimized" | "--tray" => minimized = true,
            "--service" => service = true,
            "--install-service" => install_service = true,
            "--uninstall-service" => uninstall_service = true,
            "--log-pairing-for-test" => log_pairing_for_test = true,
            "--auto-accept-files" => auto_accept_files = true,
            "--manual-accept-files" => auto_accept_files = false,
            "--data-dir" => {
                let p = iter
                    .next()
                    .ok_or_else(|| "--data-dir bir klasör yolu gerektirir".to_string())?;
                data_dir = Some(PathBuf::from(p));
            }
            other => {
                return Err(format!("Bilinmeyen argüman: {other}"));
            }
        }
    }
    Ok(CliArgs {
        headless,
        minimized,
        service,
        install_service,
        uninstall_service,
        log_pairing_for_test,
        auto_accept_files,
        data_dir,
    })
}

fn parse_args() -> Result<CliArgs, String> {
    parse_args_from(std::env::args().skip(1))
}

fn default_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Senkron")
}

fn main() {
    struct DimRestoreGuard;
    impl Drop for DimRestoreGuard {
        fn drop(&mut self) {
            senkron_desktop::screen::restore_pc_screen_dim();
            senkron_desktop::screen::restore_smooth_edge_crossing();
            senkron_desktop::screen::restore_internal_display_if_needed();
        }
    }
    let _dim_guard = DimRestoreGuard;

    let cli = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            attach_parent_console_if_needed();
            eprintln!("Hata: {e}");
            std::process::exit(2);
        }
    };

    if cli.headless {
        attach_parent_console_if_needed();
    }

    let custom_data_dir = cli.data_dir.is_some();
    let data_dir = cli.data_dir.unwrap_or_else(default_data_dir);
    if custom_data_dir {
        senkron_desktop::service::set_ipc_data_dir(&data_dir);
    }

    if cli.install_service {
        if let Err(e) = install_and_start_service(&data_dir) {
            attach_parent_console_if_needed();
            eprintln!("Hizmet kurulumu başarısız: {e}");
            std::process::exit(1);
        }
        return;
    }

    if cli.uninstall_service {
        if let Err(e) = stop_and_uninstall_service() {
            attach_parent_console_if_needed();
            eprintln!("Hizmet kaldırma başarısız: {e}");
            std::process::exit(1);
        }
        return;
    }

    if cli.service {
        if let Err(e) = run_windows_service_dispatcher(data_dir) {
            eprintln!("SenkronService hatası: {e}");
            std::process::exit(1);
        }
        return;
    }

    let store = match NoteStore::load_or_init(data_dir.clone()) {
        Ok(s) => s,
        Err(e) => {
            attach_parent_console_if_needed();
            eprintln!("Depo başlatılamadı: {e}");
            std::process::exit(1);
        }
    };
    let initial_theme = store.theme;
    let clipboard_images_dir = store.clipboard_images_dir.clone();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        .thread_stack_size(512 * 1024)
        .enable_all()
        .build()
        .expect("Tokio runtime oluşturulamadı");

    let (ui_tx, mut ui_rx) = mpsc::unbounded_channel::<UiEvent>();
    let engine = SyncEngine::new_with_options(
        store,
        WS_SERVER_PORT,
        ui_tx,
        cli.log_pairing_for_test,
        PAIR_TTL_MS,
    );
    engine.set_auto_accept_files(cli.auto_accept_files);

    if cli.headless {
        rt.block_on(async move {
            if let Err(e) = engine.start_ws_server().await {
                eprintln!("WS sunucusu başlatılamadı: {e}");
                std::process::exit(1);
            }
            if let Err(e) = engine.start_udp_discovery(default_udp_port()).await {
                eprintln!("UDP keşif uyarısı: {e}");
            }
            engine.start_p2p_listener().await;

            let device_id = engine.store.lock().await.device.device_id.clone();
            println!(
                "Senkron headless çalışıyor (device_id={}, data_dir={}, ws_port={})",
                device_id,
                data_dir.display(),
                WS_SERVER_PORT
            );

            tokio::spawn(async move { while ui_rx.recv().await.is_some() {} });

            let _ = tokio::signal::ctrl_c().await;
            engine.shutdown_all().await;
        });
        return;
    }

    let engine_net = std::sync::Arc::clone(&engine);
    let engine_shutdown = std::sync::Arc::clone(&engine);
    rt.spawn(async move {
        if let Err(e) = engine_net.start_ws_server().await {
            eprintln!("WS sunucusu hatası: {e}");
        }
        if let Err(e) = engine_net.start_udp_discovery(default_udp_port()).await {
            eprintln!("UDP keşif hatası: {e}");
        }
        engine_net.start_p2p_listener().await;
    });

    let clipboard_bridge = ClipboardBridge::new(true);
    clipboard_bridge.start_watcher(std::sync::Arc::clone(&engine), rt.handle().clone());
    {
        let cb_bridge = std::sync::Arc::clone(&clipboard_bridge);
        engine.set_remote_clipboard_callback(std::sync::Arc::new(move |item| {
            cb_bridge.apply_remote_item(&item, &clipboard_images_dir);
        }));
    }

    let start_minimized = cli.minimized;
    let icon_rgba = render_senkron_rgba(64);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Senkron — Çok Kanallı Çalışma Alanı")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([380.0, 520.0])
        .with_icon(egui::IconData {
            rgba: icon_rgba,
            width: 64,
            height: 64,
        });
    if start_minimized {
        viewport = viewport
            .with_position([-32000.0, -32000.0])
            .with_taskbar(false);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let rt_handle = rt.handle().clone();
    let app_res = eframe::run_native(
        "Senkron",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(SenkronApp::new(
                cc,
                engine,
                rt_handle,
                ui_rx,
                clipboard_bridge,
                initial_theme,
                start_minimized,
            )))
        }),
    );

    rt.block_on(engine_shutdown.shutdown_all());

    if let Err(e) = app_res {
        attach_parent_console_if_needed();
        eprintln!("Pencere başlatılamadı: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_service_flags_parse_cleanly() {
        let svc = parse_args_from(["--service", "--data-dir", "C:\\Data\\Senkron"]).unwrap();
        assert!(svc.service);
        assert!(!svc.install_service);
        assert!(!svc.uninstall_service);
        assert_eq!(svc.data_dir, Some(PathBuf::from("C:\\Data\\Senkron")));

        let inst = parse_args_from(["--install-service"]).unwrap();
        assert!(inst.install_service);
        assert!(!inst.service);

        let uninst = parse_args_from(["--uninstall-service"]).unwrap();
        assert!(uninst.uninstall_service);

        let mini = parse_args_from(["--minimized"]).unwrap();
        assert!(mini.minimized);
        let tray = parse_args_from(["--tray"]).unwrap();
        assert!(tray.minimized);

        assert!(parse_args_from(["--data-dir"]).is_err());
        assert!(parse_args_from(["--unknown-flag"]).is_err());
    }
}
