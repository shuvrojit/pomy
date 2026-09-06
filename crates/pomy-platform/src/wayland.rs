use pomy_core::Activity;
use serde_json::Value;

pub fn parse_hyprland(json: &str) -> Result<Activity, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "Invalid Hyprland response")?;
    Ok(application(
        value.get("class").and_then(Value::as_str),
        value.get("title").and_then(Value::as_str),
    ))
}

pub fn parse_sway(json: &str) -> Result<Activity, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "Invalid Sway response")?;
    Ok(focused(&value).unwrap_or_else(|| Activity::Unknown("No focused application".into())))
}

fn application(name: Option<&str>, title: Option<&str>) -> Activity {
    match name.filter(|name| !name.is_empty()) {
        Some(name) => Activity::App {
            name: name.into(),
            title: title.filter(|s| !s.is_empty()).map(str::to_owned),
        },
        None => Activity::Unknown("No focused application".into()),
    }
}

fn focused(node: &Value) -> Option<Activity> {
    let app = node
        .get("app_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| node.get("window_properties")?.get("class")?.as_str());
    if node.get("focused").and_then(Value::as_bool) == Some(true) && app.is_some() {
        return Some(application(app, node.get("name").and_then(Value::as_str)));
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node.get(key).and_then(Value::as_array) {
            for child in children {
                if let Some(activity) = focused(child) {
                    return Some(activity);
                }
            }
        }
    }
    None
}
