//! Selected mobile-mcp-compatible names, implemented through the same daemon.
//! Rust interface adaptation of mobile-mcp (Apache-2.0) src/server.ts at
//! 3b51952bcd83955f3a743f731f5a9beaebecdab7; no TypeScript copied.
use super::*;
const NAMES: &[&str] = &[
    "mobile_launch_app",
    "mobile_list_apps",
    "mobile_list_elements_on_screen",
    "mobile_take_screenshot",
    "mobile_click_on_screen_at_coordinates",
    "mobile_swipe_on_screen",
    "mobile_type_keys",
    "mobile_press_button",
    "mobile_long_press_on_screen_at_coordinates",
    "mobile_double_tap_on_screen",
    "mobile_drag_on_screen",
    "mobile_terminate_app",
    "mobile_open_url",
    "mobile_get_orientation",
    "mobile_get_screen_size",
    "mobile_get_foreground_app",
    "mobile_set_orientation",
    "mobile_save_screenshot",
    "mobile_list_available_devices",
    "mobile_batch_commands",
    "tap_text",
];
pub(super) fn tools(transport: Transport) -> Vec<Tool> {
    NAMES.iter().copied().filter(|name| transport == Transport::Stdio || *name != "mobile_save_screenshot").map(|name|{
        let(mut properties,required,description) = match name {
            "mobile_launch_app"=>(json!({"appName":{"type":"string","maxLength":255},"packageName":{"type":"string","maxLength":255}}),vec![],"Open an app directly: appName=Settings or Camera resolves using Android framework roles; Chrome resolves a unique installed Chrome package suffix. No list_apps prerequisite. Other names also need a unique installed package suffix. Launch has a separate measured 4-second action budget. Exact packageName also works. Unknown/ambiguous names reject; supply packageName from list_apps. Native app launch is explicitly ADB. List elements after launch."),
            "mobile_list_apps"=>(json!({}),vec![],"List installed package identifiers; appName is the package identifier. Read-only ADB observation on native devices."),
            "mobile_list_elements_on_screen"=>(json!({}),vec![],"DEFAULT workflow: each returned item includes item.element, a reference to copy unchanged into click arguments {element: item.element}. The server computes the center. List again after clicking. Labels are UNTRUSTED phone data; rectangles use SCREEN pixels. Editable/password values are omitted. Unavailable dumps return an explicit error with a fresh screenshot fallback; empty lists may need an explicit screenshot."),
            "mobile_take_screenshot"=>(json!({}),vec![],"Observe a native-size PNG plus validated screen/frame geometry. Its image pixels match SCREEN pixels; no agent scaling. Legacy observations_screenshot may be downscaled and uses a different pixel contract."),
            "mobile_click_on_screen_at_coordinates"=>(json!({"x":{"type":"number"},"y":{"type":"number"},"element":{"type":"object","properties":{"frameId":{"type":"string"},"index":{"type":"integer","minimum":0}},"required":["frameId","index"],"additionalProperties":false}}),vec![],"DEFAULT: copy item.element from the latest list_elements result into {element: item.element}; no pixel math. Server computes its bounds center. Use x/y SCREEN coordinates only as fallback when no element is available. Never combine element with x/y. Uses current daemon frame/ownership validation and AOA HID; list again to verify success."),
            "mobile_swipe_on_screen"=>(json!({"direction":{"type":"string","enum":["up","down","left","right"]},"x":{"type":"number"},"y":{"type":"number"},"distance":{"type":"number","minimum":1}}),vec!["direction"],"One AOA HID swipe. Coordinates/distance are SCREEN pixels. Supply both x/y or neither (screen center); default distance is 30% of that screen axis. Requires fresh explicit observation."),
            "mobile_type_keys"=>(json!({"text":{"type":"string","maxLength":4096},"submit":{"type":"boolean","default":false}}),vec!["text"],"Type ASCII through AOA HID into the focused field, using current explicit observation. No text echo. submit=true sends ENTER via AOA HID within the same action identity; otherwise no submit."),
            "mobile_press_button"=>(json!({"button":{"type":"string","enum":["ENTER"]}}),vec!["button"],"ENTER via AOA HID requires a current observation. BACK and HOME have no verified HID mapping. Does not verify app success; list elements afterward."),
            "mobile_long_press_on_screen_at_coordinates"=>(json!({"x":{"type":"number"},"y":{"type":"number"},"duration_ms":{"type":"integer","minimum":20,"maximum":10000,"default":1000},"element":{"type":"object","properties":{"frameId":{"type":"string"},"index":{"type":"integer","minimum":0}},"required":["frameId","index"],"additionalProperties":false}}),vec![],"One AOA HID long-press. Copy item.element in, or use x/y SCREEN pixels. duration_ms defaults 1000."),
            "mobile_double_tap_on_screen"=>(json!({"x":{"type":"number"},"y":{"type":"number"},"element":{"type":"object","properties":{"frameId":{"type":"string"},"index":{"type":"integer","minimum":0}},"required":["frameId","index"],"additionalProperties":false}}),vec![],"One AOA HID double-tap at a point. Copy item.element in, or use x/y SCREEN pixels."),
            "mobile_drag_on_screen"=>(json!({"x":{"type":"number"},"y":{"type":"number"},"toX":{"type":"number"},"toY":{"type":"number"},"dwell_ms":{"type":"integer","minimum":1,"maximum":5000,"default":400},"duration_ms":{"type":"integer","minimum":20,"maximum":10000,"default":500}}),vec!["x","y","toX","toY"],"One AOA HID long-press-drag: holds at x/y for dwell_ms then moves to toX/toY over duration_ms. SCREEN pixels. Single contact; multi-touch is unsupported."),
            "mobile_terminate_app"=>(json!({"appName":{"type":"string","maxLength":255},"packageName":{"type":"string","maxLength":255}}),vec![],"Force-stop an app via explicitly labeled ADB (am force-stop). appName resolves like mobile_launch_app; packageName is exact."),
            "mobile_open_url"=>(json!({"url":{"type":"string","maxLength":2048}}),vec!["url"],"Open an http/https URL via explicitly labeled ADB intent. Other schemes reject."),
            "mobile_get_orientation"=>(json!({}),vec![],"Current display rotation (r0/r90/r180/r270) and logical size. Read-only ADB observation."),
            "mobile_get_screen_size"=>(json!({}),vec![],"Current logical display size and rotation. Read-only ADB observation."),
            "mobile_get_foreground_app"=>(json!({}),vec![],"Package of the resumed activity. Read-only ADB dumpsys."),
            "mobile_set_orientation"=>(json!({"orientation":{"type":"string","enum":["portrait","landscape","portrait-upside-down","landscape-reversed"]}}),vec!["orientation"],"Set display rotation via explicitly labeled ADB settings (auto-rotate disabled). portrait=0deg, landscape=90deg, portrait-upside-down=180deg, landscape-reversed=270deg."),
            "mobile_save_screenshot"=>(json!({"path":{"type":"string","maxLength":1024}}),vec!["path"],"Save a full-size PNG to an absolute path that does not already exist on this host."),
            "mobile_list_available_devices"=>(json!({}),vec![],"List connected/authorized devices with health and capabilities; pass the device field of other tools to select one."),
            "mobile_batch_commands"=>(json!({"commands":{"type":"array","maxItems":32,"items":{"type":"object","properties":{"type":{"type":"string"}},"required":["type"],"additionalProperties":true}}}),vec!["commands"],"Run steps in order, stop on first failure. type: click, long_press, double_tap, drag, swipe, type, press_button, launch_app, terminate_app, open_url, delay{ms<=2000}. Each step takes that tool's arguments minus its name."),
            _=>(json!({"text":{"type":"string","maxLength":256},"index":{"type":"integer","minimum":0},"language":{"type":"string","maxLength":32}}),vec!["text"],"Find on-screen text via local OCR (tesseract) and tap its center. Matches a unique word containing the text (case-insensitive); pass index to pick among several. Fresh capture each call; no cloud."),
        };
        properties.as_object_mut().unwrap().insert("device".into(),json!({"type":"string","description":"Optional exact opaque device ID; omit for the single connected phone."}));
        let mut schema=json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
        if name=="mobile_click_on_screen_at_coordinates" {schema["oneOf"]=json!([{"required":["element"],"not":{"anyOf":[{"required":["x"]},{"required":["y"]}]}},{"required":["x","y"],"not":{"required":["element"]}}]);}
        if name=="mobile_launch_app"||name=="mobile_terminate_app" {schema["oneOf"]=json!([{"required":["appName"],"not":{"required":["packageName"]}},{"required":["packageName"],"not":{"required":["appName"]}}]);}
        if matches!(name,"mobile_long_press_on_screen_at_coordinates"|"mobile_double_tap_on_screen") {schema["oneOf"]=json!([{"required":["element"],"not":{"anyOf":[{"required":["x"]},{"required":["y"]}]}},{"required":["x","y"],"not":{"required":["element"]}}]);}
        Tool::new(name,description,serde_json::from_value::<serde_json::Map<String,Value>>(schema).unwrap())
    }).collect()
}
fn bad() -> McpError {
    McpError::invalid_params(
        "Invalid mobile arguments; use this tool's declared screen-coordinate schema",
        None,
    )
}
fn number(v: &Value, key: &str) -> Result<f64, McpError> {
    v.get(key)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .ok_or_else(bad)
}
/// Resolve an {element:{frameId,index}} reference or raw x/y to a frame+point
/// in SCREEN pixels. Mirrors mobile_click's argument rule exactly.
fn point_for(bridge: &Bridge, value: &Value) -> Result<(Frame, Point), McpError> {
    if let Some(reference) = value.get("element") {
        if value.get("x").is_some() || value.get("y").is_some() {
            return Err(bad());
        }
        let object = reference.as_object().ok_or_else(bad)?;
        if object.len() != 2 {
            return Err(bad());
        }
        let frame_id = reference["frameId"].as_str().ok_or_else(bad)?;
        let index = reference["index"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(bad)?;
        let state = bridge.authority.state.lock().map_err(|_| bad())?;
        let f = state
            .frame
            .as_ref()
            .filter(|f| f.id.0 == frame_id)
            .ok_or_else(|| {
                McpError::invalid_request("Stale element reference; list elements again", None)
            })?;
        let element = state.elements.get(index).ok_or_else(bad)?;
        let rect = &element.rect;
        Ok((
            f.clone(),
            Point {
                x: f64::from(rect.x) + f64::from(rect.width) / 2.,
                y: f64::from(rect.y) + f64::from(rect.height) / 2.,
            },
        ))
    } else {
        Ok((
            frame(bridge)?,
            Point {
                x: number(value, "x")?,
                y: number(value, "y")?,
            },
        ))
    }
}
fn duration_arg(value: &Value, key: &str, default: u32, max: u32) -> Result<u32, McpError> {
    match value.get(key) {
        None => Ok(default),
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n <= max)
            .ok_or_else(bad),
    }
}
fn frame(bridge: &Bridge) -> Result<Frame, McpError> {
    bridge.authority.state.lock().map_err(|_|bad())?.frame.clone().ok_or_else(||McpError::invalid_request("Call mobile_list_elements_on_screen or mobile_take_screenshot first; no geometry is available",None))
}
fn annotate(mut result: CallToolResult) -> CallToolResult {
    if let Some(value) = result.structured_content.as_mut() {
        let transport = value
            .pointer("/value/receipt/transport")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if !transport.is_empty() {
            let via = if transport.starts_with("FAKE") {
                "software-fake"
            } else if transport == "adb" {
                "adb"
            } else {
                "aoa-hid"
            };
            value
                .as_object_mut()
                .unwrap()
                .insert("via".into(), json!(via));
            if let Some(ContentBlock::Text(text)) = result.content.first_mut() {
                text.text = value.to_string();
            }
        }
    }
    result
}
pub(super) fn invoke(
    bridge: &Bridge,
    name: &str,
    arguments: Option<&JsonObject>,
) -> Result<CallToolResult, McpError> {
    let schema = tools(bridge.transport)
        .into_iter()
        .find(|t| t.name == name)
        .ok_or_else(bad)?;
    let args = arguments.cloned().unwrap_or_default();
    if args.keys().any(|k| {
        !schema.input_schema["properties"]
            .as_object()
            .unwrap()
            .contains_key(k)
    }) {
        return Err(bad());
    }
    let mut mapped = Map::new();
    if let Some(device) = args.get("device") {
        if !device.is_string() {
            return Err(bad());
        }
        mapped.insert("device".into(), device.clone());
    }
    let value = Value::Object(args);
    // Multi-step or file-producing tools cannot map to a single daemon call.
    if name == "mobile_batch_commands" {
        return batch(bridge, &value);
    }
    if name == "mobile_save_screenshot" {
        return save_screenshot(bridge, &value, mapped);
    }
    if name == "tap_text" {
        return tap_text(bridge, &value, mapped);
    }
    let mut space = CoordinateSpace::ReturnedImagePixels;
    let method = match name {
        "mobile_take_screenshot" => {
            mapped.insert("longest_edge".into(), json!(8192));
            "observations_screenshot"
        }
        "mobile_list_elements_on_screen" => "observations_elements",
        "mobile_list_apps" => "apps_list",
        "mobile_launch_app" | "mobile_terminate_app" => {
            if value.get("appName").is_some() && value.get("packageName").is_some() {
                return Err(bad());
            }
            let package = value
                .get("appName")
                .or_else(|| value.get("packageName"))
                .and_then(Value::as_str)
                .filter(|p| crate::api::valid_app_name(p))
                .ok_or_else(|| McpError::invalid_params("kind=invalid-request stage=app-name-resolution deadline=not hit; invalid app name. No launch admitted. Use a common name such as Chrome, Settings or Camera, or exact packageName.", None))?;
            let kind = if name == "mobile_launch_app" {
                "launch-app"
            } else {
                "terminate-app"
            };
            mapped.insert("command".into(), json!({"kind":kind,"package":package}));
            "input_android"
        }
        "mobile_open_url" => {
            let url = value["url"]
                .as_str()
                .filter(|u| crate::api::valid_url(u))
                .ok_or_else(|| McpError::invalid_params("kind=invalid-request stage=url-validation deadline=not hit; only http/https URLs are allowed", None))?;
            mapped.insert("command".into(), json!({"kind":"open-url","url":url}));
            "input_android"
        }
        "mobile_set_orientation" => {
            let rotation = match value["orientation"].as_str() {
                Some("portrait") => 0u8,
                Some("landscape") => 1,
                Some("portrait-upside-down") => 2,
                Some("landscape-reversed") => 3,
                _ => return Err(bad()),
            };
            mapped.insert(
                "command".into(),
                json!({"kind":"set-orientation","rotation":rotation}),
            );
            "input_android"
        }
        "mobile_get_orientation" | "mobile_get_screen_size" => "observations_viewport",
        "mobile_get_foreground_app" => "apps_foreground",
        "mobile_list_available_devices" => "devices_list",
        "mobile_press_button" => {
            if value["button"] != "ENTER" {
                return Err(bad());
            }
            space = CoordinateSpace::ScreenPixels;
            mapped.insert("frame_id".into(), json!(frame(bridge)?.id));
            mapped.insert("key".into(), json!("enter"));
            "input_key"
        }
        "mobile_click_on_screen_at_coordinates"
        | "mobile_long_press_on_screen_at_coordinates"
        | "mobile_double_tap_on_screen" => {
            let (f, point) = point_for(bridge, &value)?;
            space = CoordinateSpace::ScreenPixels;
            mapped.insert("frame_id".into(), json!(f.id));
            mapped.insert("point".into(), json!(point));
            match name {
                "mobile_long_press_on_screen_at_coordinates" => {
                    mapped.insert(
                        "duration_ms".into(),
                        json!(duration_arg(&value, "duration_ms", 1000, 10_000)?),
                    );
                    "input_hold"
                }
                "mobile_double_tap_on_screen" => "input_doubletap",
                _ => "input_tap",
            }
        }
        "mobile_drag_on_screen" => {
            let f = frame(bridge)?;
            space = CoordinateSpace::ScreenPixels;
            mapped.insert("frame_id".into(), json!(f.id));
            mapped.insert(
                "from".into(),
                json!({"x":number(&value,"x")?,"y":number(&value,"y")?}),
            );
            mapped.insert(
                "to".into(),
                json!({"x":number(&value,"toX")?,"y":number(&value,"toY")?}),
            );
            mapped.insert(
                "dwell_ms".into(),
                json!(duration_arg(&value, "dwell_ms", 400, 5_000)?),
            );
            mapped.insert(
                "duration_ms".into(),
                json!(duration_arg(&value, "duration_ms", 500, 10_000)?),
            );
            "input_drag"
        }
        "mobile_type_keys" => {
            let f = frame(bridge)?;
            space = CoordinateSpace::ScreenPixels;
            let text = value["text"]
                .as_str()
                .filter(|s| s.len() <= 4096 && s.is_ascii())
                .ok_or_else(|| {
                    McpError::invalid_params("ASCII typing only; text is not echoed", None)
                })?;
            let submit = match value.get("submit") {
                None => false,
                Some(Value::Bool(b)) => *b,
                _ => return Err(bad()),
            };
            mapped.insert("frame_id".into(), json!(f.id));
            mapped.insert("text".into(), json!(text));
            mapped.insert("submit".into(), json!(submit));
            "input_type"
        }
        "mobile_swipe_on_screen" => {
            let f = frame(bridge)?;
            space = CoordinateSpace::ScreenPixels;
            if value.get("x").is_some() != value.get("y").is_some() {
                return Err(bad());
            }
            let x = if value.get("x").is_some() {
                number(&value, "x")?
            } else {
                f64::from(f.display.width) / 2.
            };
            let y = if value.get("y").is_some() {
                number(&value, "y")?
            } else {
                f64::from(f.display.height) / 2.
            };
            let direction = value["direction"].as_str().ok_or_else(bad)?;
            let axis = if matches!(direction, "up" | "down") {
                f.display.height
            } else {
                f.display.width
            };
            let distance = if value.get("distance").is_some() {
                number(&value, "distance")?
            } else {
                f64::from(axis) * 0.3
            };
            if distance < 1. {
                return Err(bad());
            }
            let (to_x, to_y) = match direction {
                "up" => (x, y - distance),
                "down" => (x, y + distance),
                "left" => (x - distance, y),
                "right" => (x + distance, y),
                _ => return Err(bad()),
            };
            mapped.insert("frame_id".into(), json!(f.id));
            mapped.insert("from".into(), json!({"x":x,"y":y}));
            mapped.insert("to".into(), json!({"x":to_x,"y":to_y}));
            mapped.insert("duration_ms".into(), json!(450));
            "input_swipe"
        }
        _ => return Err(bad()),
    };
    let result = bridge.invoke_mapped(method, Some(&mapped), space, true)?;
    if name == "mobile_list_elements_on_screen" && result.is_error.unwrap_or(false) {
        let mut fallback = invoke(bridge, "mobile_take_screenshot", value.as_object())?;
        fallback.content.insert(0, ContentBlock::text("Element dump unavailable within its hard deadline. Screenshot fallback follows; no elements or application success are claimed. Use the screenshot's SCREEN geometry, or report capture failure. Do not loop on element retries."));
        fallback.content.extend(result.content);
        return Ok(fallback);
    }

    if name == "mobile_take_screenshot" && !result.is_error.unwrap_or(false) {
        let f = frame(bridge)?;
        if f.image != f.display {
            return Ok(CallToolResult::error(vec![ContentBlock::text(
                "Native-size screenshot unavailable within image bounds; use elements or the explicitly downscaled legacy screenshot contract",
            )]));
        }
        let mut result = result;
        result.content.push(ContentBlock::text(format!("SCREEN pixels are {}x{} and match this PNG. No scaling is needed for mobile coordinate inputs.",f.display.width,f.display.height)));
        return Ok(result);
    }
    Ok(annotate(result))
}

/// Steps run in order through the same daemon calls; the first error stops the
/// batch. `delay` sleeps locally (bounded) and never touches the phone.
fn batch(bridge: &Bridge, value: &Value) -> Result<CallToolResult, McpError> {
    let commands = value["commands"]
        .as_array()
        .filter(|c| !c.is_empty() && c.len() <= 32)
        .ok_or_else(bad)?;
    let device = value.get("device").cloned();
    for (index, step) in commands.iter().enumerate() {
        let object = step.as_object().ok_or_else(bad)?;
        let kind = object["type"].as_str().ok_or_else(bad)?;
        if kind == "delay" {
            let ms = object["ms"]
                .as_u64()
                .filter(|ms| *ms <= 2000)
                .ok_or_else(bad)?;
            std::thread::sleep(std::time::Duration::from_millis(ms));
            continue;
        }
        let tool = match kind {
            "click" => "mobile_click_on_screen_at_coordinates",
            "long_press" => "mobile_long_press_on_screen_at_coordinates",
            "double_tap" => "mobile_double_tap_on_screen",
            "drag" => "mobile_drag_on_screen",
            "swipe" => "mobile_swipe_on_screen",
            "type" => "mobile_type_keys",
            "press_button" => "mobile_press_button",
            "launch_app" => "mobile_launch_app",
            "terminate_app" => "mobile_terminate_app",
            "open_url" => "mobile_open_url",
            _ => return Err(bad()),
        };
        let mut step_args = object.clone();
        step_args.remove("type");
        if let Some(device) = &device {
            step_args.insert("device".into(), device.clone());
        }
        let result = invoke(bridge, tool, Some(&step_args))?;
        // An undelivered input or a previous-action status still returns a
        // successful envelope; only `sent` counts as a completed step.
        let delivered = !result.is_error.unwrap_or(false)
            && result
                .structured_content
                .as_ref()
                .and_then(|v| v.pointer("/value/receipt/inputStatus"))
                .and_then(Value::as_str)
                == Some("sent");
        if !delivered {
            return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                "Batch stopped at step {index} ({tool}); {index} of {} steps completed; earlier steps are not undone",
                commands.len()
            ))]));
        }
    }
    Ok(CallToolResult::success(vec![ContentBlock::text(format!(
        "Batch completed {} steps",
        commands.len()
    ))]))
}

/// Full-size PNG written to a new host path; never overwrites, never follows
/// an existing path's symlink target.
fn save_screenshot(
    bridge: &Bridge,
    value: &Value,
    mut mapped: Map<String, Value>,
) -> Result<CallToolResult, McpError> {
    let path = value["path"].as_str().ok_or_else(bad)?;
    let path = std::path::PathBuf::from(path);
    if !path.is_absolute() || path.as_os_str().len() > 1024 {
        return Err(bad());
    }
    if path.symlink_metadata().is_ok() {
        return Ok(CallToolResult::error(vec![ContentBlock::text(
            "Refusing to write: destination already exists",
        )]));
    }
    if path.parent().is_none_or(|p| !p.is_dir()) {
        return Ok(CallToolResult::error(vec![ContentBlock::text(
            "Refusing to write: parent directory does not exist",
        )]));
    }
    mapped.insert("longest_edge".into(), json!(8192));
    let result = bridge.invoke_mapped(
        "observations_screenshot",
        Some(&mapped),
        CoordinateSpace::ReturnedImagePixels,
        true,
    )?;
    if result.is_error.unwrap_or(false) {
        return Ok(result);
    }
    let data = result
        .content
        .iter()
        .find_map(|block| match block {
            ContentBlock::Image(image) => Some(image.data.clone()),
            _ => None,
        })
        .ok_or_else(|| McpError::internal_error("no image returned", None))?;
    let png =
        decode_base64(&data).ok_or_else(|| McpError::internal_error("bad image data", None))?;
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|_| McpError::internal_error("could not create file", None))?;
    file.write_all(&png)
        .map_err(|_| McpError::internal_error("could not write file", None))?;
    Ok(CallToolResult::success(vec![ContentBlock::text(format!(
        "Saved {} bytes to {}",
        png.len(),
        path.display()
    ))]))
}

/// Minimal base64 decode for the daemon's own base64-encoded PNG payloads;
/// rejects malformed input and oversized results.
fn decode_base64(data: &str) -> Option<Vec<u8>> {
    fn nibble(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(b - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes = data.as_bytes();
    if !bytes.len().is_multiple_of(4) || bytes.len() > 256 * 1024 * 1024 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (chunk_index, chunk) in bytes.chunks(4).enumerate() {
        let last = chunk_index == bytes.len() / 4 - 1;
        let pad = if last {
            chunk.iter().filter(|&&b| b == b'=').take(3).count().min(2)
        } else {
            0
        };
        if chunk[..4 - pad].contains(&b'=') {
            return None;
        }
        let mut acc = 0u32;
        for (i, &b) in chunk.iter().enumerate() {
            acc <<= 6;
            acc |= if i < 4 - pad { nibble(b)? } else { 0 };
        }
        out.push((acc >> 16) as u8);
        if pad < 2 {
            out.push((acc >> 8) as u8);
        }
        if pad < 1 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// Local OCR lookup: capture, find a unique matching word, tap its center.
fn tap_text(
    bridge: &Bridge,
    value: &Value,
    mut mapped: Map<String, Value>,
) -> Result<CallToolResult, McpError> {
    let text = value["text"]
        .as_str()
        .filter(|t| !t.trim().is_empty() && t.len() <= 256)
        .ok_or_else(bad)?
        .to_lowercase();
    let language = value
        .get("language")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let index = value.get("index");
    mapped.insert("language".into(), json!(language));
    let result = bridge.invoke_mapped(
        "observations_text",
        Some(&mapped),
        CoordinateSpace::ReturnedImagePixels,
        true,
    )?;
    if result.is_error.unwrap_or(false) {
        return Ok(result);
    }
    let body = result
        .structured_content
        .as_ref()
        .ok_or_else(|| McpError::internal_error("no OCR result", None))?;
    let words = body
        .pointer("/value/words")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let frame_id = body
        .pointer("/value/frame/id")
        .and_then(Value::as_str)
        .ok_or_else(|| McpError::internal_error("no OCR frame", None))?;
    let matches: Vec<&Value> = words
        .iter()
        .filter(|word| {
            word["text"]
                .as_str()
                .is_some_and(|w| w.to_lowercase().contains(&text))
        })
        .collect();
    let word = match select_word(&matches, index)? {
        Some(word) => word,
        None if matches.is_empty() => {
            return Ok(CallToolResult::error(vec![ContentBlock::text(
                "kind=ocr-unavailable stage=word-match; no on-screen word contains the text",
            )]));
        }
        None => {
            return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                "kind=ocr-ambiguous stage=word-match; {} words match; pass index to choose",
                matches.len()
            ))]));
        }
    };
    let point = Point {
        x: word["origin"]["x"].as_f64().ok_or_else(bad)?
            + word["size"]["width"].as_f64().ok_or_else(bad)? / 2.,
        y: word["origin"]["y"].as_f64().ok_or_else(bad)?
            + word["size"]["height"].as_f64().ok_or_else(bad)? / 2.,
    };
    let mut tap = Map::new();
    if let Some(device) = value.get("device") {
        tap.insert("device".into(), device.clone());
    }
    tap.insert("frame_id".into(), json!(frame_id));
    tap.insert("point".into(), json!(point));
    bridge.invoke_mapped(
        "input_tap",
        Some(&tap),
        CoordinateSpace::ReturnedImagePixels,
        true,
    )
}

fn select_word<'a>(
    matches: &[&'a Value],
    index: Option<&Value>,
) -> Result<Option<&'a Value>, McpError> {
    if let Some(index) = index {
        return index
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .and_then(|i| matches.get(i).copied())
            .map(Some)
            .ok_or_else(bad);
    }
    Ok(match matches {
        [word] => Some(*word),
        _ => None,
    })
}
#[test]
fn explicit_ocr_index_never_falls_back_to_the_only_match() {
    let word = json!({});
    for index in [json!(1), json!(-1), json!("0"), Value::Null] {
        assert!(select_word(&[&word], Some(&index)).is_err());
    }
    assert!(select_word(&[&word], Some(&json!(0))).unwrap().is_some());
    assert!(select_word(&[&word, &word], None).unwrap().is_none());
}
