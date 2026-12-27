//! Compile declarative input into an immutable shot. No OSC or Unity
//! calls during compilation. All nested fields have passed the MCP schema.
use super::*;

pub(super) struct Cue {
    pub at: u64,
    pub action: Action,
    pub args: Value,
}

pub(super) struct Plan {
    pub id: String,
    pub generation: u64,
    pub duration: u64,
    pub recording: String,
    pub dolly: Option<String>,
    pub cues: Vec<Cue>,
    pub source: Value,
}

fn id() -> Res<String> {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn at(v: &Value) -> u64 {
    v["at_ms"].as_u64().unwrap()
}

pub(super) fn path(points: &Value) -> Res<Value> {
    let points = points.as_array().ok_or("Missing camera points")?;
    if points.len() < 2 || at(&points[0]) != 0 {
        return Err("A camera path needs at least two points, starting at zero".into());
    }
    let mut out = Vec::new();
    let xyz = |v: &Value| json!({"X":v[0],"Y":v[1],"Z":v[2]});
    for (i, p) in points.iter().enumerate() {
        // VRChat measures segment time on the point at the start of it.
        let ms = points
            .get(i + 1)
            .map_or(1000, |next| at(next).saturating_sub(at(p)));
        if !(100..=60000).contains(&ms) {
            return Err(format!(
                "Camera point {i} needs 100–60000 ms to the next point"
            ));
        }
        out.push(json!({
            "Position":xyz(&p["position"]), "Rotation":xyz(&p["rotation"]),
            "Zoom":p["zoom"].as_f64().unwrap_or(45.),
            "FocalDistance":p["focal_distance"].as_f64().unwrap_or(1.5),
            "Aperture":p["aperture"].as_f64().unwrap_or(15.),
            "Duration":ms as f64/1000., "IsLocal":true,"Index":-1,"Path":0
        }));
    }
    Ok(json!({"duration_ms":at(points.last().unwrap()),"dolly":out}))
}

impl Plan {
    pub fn compile(e: &Engine, args: &Value) -> Res<Self> {
        let duration = args["duration_ms"].as_u64().unwrap();
        let recording = args["recording"].as_str().unwrap_or("none");
        let dolly = if args["camera"].as_array().is_some_and(|p| !p.is_empty()) {
            let result = path(&args["camera"])?;
            if result["duration_ms"] != duration {
                return Err("Camera must end at duration_ms".into());
            }
            Some(result["dolly"].to_string())
        } else {
            None
        };
        if !matches!(recording, "none" | "dolly") {
            return Err("Recording must be none or dolly".into());
        }
        if recording == "dolly" && (dolly.is_none() || duration > 60000) {
            return Err("Built-in video requires a Dolly path of 60 s or less".into());
        }
        let tools = e.mcp_tools();
        let mut cues = vec![];
        for (i, event) in args["events"].as_array().into_iter().flatten().enumerate() {
            let when = at(event);
            if when >= duration {
                return Err(format!("Event {i} must occur before duration_ms"));
            }
            let name = event["tool"].as_str().unwrap();
            let name = match name.strip_prefix("param:") {
                Some(p) => tools.parameter_tool(p, &e.active)?,
                None => name,
            };
            let arguments = event.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let action = tools
                .resolve(name, &arguments)
                .map_err(|err| format!("Event {i}: {err}"))?;
            // No nested programs, arbitrary addresses, chat, microphone, menus,
            // avatar changes, independent captures or out-of-band Dolly actions.
            let allowed = match action {
                Action::Control(_) | Action::Shortcut(..) | Action::Vector(..) => true,
                Action::Parameter(p, _) => p.starts_with(PREFIX) || p.starts_with("/usercamera/"),
                Action::Hold(p, ..) => {
                    p.starts_with(PREFIX)
                        || (p.starts_with("/input/")
                            && !name.starts_with("vrc_input_")
                            && !name.starts_with("vrc_quick_menu_")
                            && !matches!(
                                p.as_str(),
                                "/input/Voice" | "/input/PanicButton" | "/input/AFKToggle"
                            ))
                }
                _ => false,
            };
            if !allowed {
                return Err(format!("Event {i}: {name} is not a timeline control"));
            }
            cues.push(Cue {
                at: when,
                action: action.clone(),
                args: arguments,
            });
        }
        if cues.is_empty() && dolly.is_none() && recording == "none" {
            return Err("Empty timeline".into());
        }
        cues.sort_by_key(|cue| cue.at);
        Ok(Self {
            id: id()?,
            generation: e.generation,
            duration,
            recording: recording.into(),
            dolly,
            cues,
            source: args.clone(),
        })
    }
}
