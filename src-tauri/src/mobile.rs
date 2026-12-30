use serde_json::Value;

#[cfg(target_os = "android")]
struct Audio(tauri::plugin::PluginHandle<tauri::Wry>);

#[cfg(target_os = "android")]
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri::Manager;
    tauri::plugin::Builder::new("lowfi-audio")
        .setup(|app, api| {
            let plugin = api.register_android_plugin("dev.lowderplay.lowfi", "AudioPlugin")?;
            app.manage(Audio(plugin));
            Ok(())
        })
        .build()
}

#[tauri::command]
pub async fn audio(
    app: tauri::AppHandle,
    action: String,
    tracks: Option<Vec<Value>>,
    position: Option<f64>,
    paused: Option<bool>,
    history: Option<Value>,
) -> Result<Value, String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let payload = serde_json::json!({
            "action": action,
            "history": history,
            "tracks": tracks.unwrap_or_default(),
            "position": position.unwrap_or_default(),
            "paused": paused.unwrap_or_default(),
        });
        app.state::<Audio>()
            .0
            .run_mobile_plugin_async("audio", payload)
            .await
            .map_err(|_| "Could not reach Android's media player. Try again.".to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, action, tracks, position, paused, history);
        Err("Native playback is only available on Android.".into())
    }
}

#[tauri::command]
#[cfg(target_os = "android")]
pub async fn credential(
    app: tauri::AppHandle,
    account: String,
    password: Option<String>,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        let payload = serde_json::json!({ "account": account, "password": password });
        let result = app
            .state::<Audio>()
            .0
            .run_mobile_plugin_async::<Value>("credential", payload)
            .await
            .map_err(|_| "Could not access saved login. Sign in again.".to_string())?;
        Ok(result["password"].as_str().map(str::to_owned))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, account, password);
        Err("Android Keystore is unavailable on this device.".into())
    }
}
