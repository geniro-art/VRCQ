//! The state document polled by the panel.
use super::*;

impl Engine {
    pub(super) fn snapshot(&self, monitor: bool) -> Value {
        let height = |path: &str| self.access.signal(path)?.as_f64();
        // Built-in states reported by the avatar; null until VRChat sends them.
        let reported = |name: &str| {
            self.observed
                .get(name)
                .filter(|_| !self.access.unknown.contains(name))
                .and_then(Value::as_bool)
        };
        let default_height = self
            .observed
            .get("EyeHeightAsMeters")
            .and_then(Value::as_f64)
            .zip(self.observed.get("ScaleFactor").and_then(Value::as_f64))
            .map(|(metres, scale)| metres / scale)
            .filter(|h| (0.1..=100.).contains(h));
        let scaling_allowed =
            self.access.signal_bool("/avatar/eyeheightscalingallowed") != Some(false);
        let mode = |enabled: bool, hidden: bool| match (enabled, hidden) {
            (false, _) => "off",
            (true, false) => "ui",
            (true, true) => "background",
        };
        json!({
            "config":self.config,"avatar":self.avatar,"active":self.active,
            "initial":self.active.iter().map(|a| {
                a.control.address.strip_prefix(PREFIX).and_then(|p| self.initial.get(p))
            }).collect::<Vec<_>>(),
            "timeline":self.studio.status(),"pose":self.pose_status(),
            "disabledProfiles":self.disabled,
            "cameraOpen":self.camera_open,"viewpoint":self.viewpoint(),
            "gimmicksPausedByCamera":self.camera_pauses_gimmicks(),
            "micMuted":reported("MuteSelf"),"afk":reported("AFK"),
            "floats":self.params.iter().filter(|(_,v)|v.is_f64()).map(|(p,_)|p).collect::<Vec<_>>(),
            "conflicts":self.conflicts,"params":self.params,"generation":self.generation,
            "startup":self.startup,"unityStartup":self.unity_startup,"simulation":self.simulation,
            "startupModes":{
                "unity":mode(self.unity_startup,self.unity_startup_headless()),
                "vrchat":mode(self.startup,self.startup_headless())
            },
            "connected":self.connected(),"sourceProfile":self.source,
            "remote":self.port(),"receive":self.receive,"rx":self.rx,"tx":self.tx,
            "errors":[&self.discovery_error,&self.bundle_error,&self.catalog.errors.join(" · ")],
            "presets":self.catalog.presets.iter().enumerate().map(|(index,m)|json!({
                "name":m.name,"active":self.active.iter().any(|a|a.preset_index == Some(index))
            })).collect::<Vec<_>>(),
            "hasExpressions": self.has_menu(),
            "unity":self.unity.iter().map(|m|&m.name).collect::<Vec<_>>(),
            "log":monitor.then_some(&self.log),"held":self.held.keys().collect::<Vec<_>>(),
            "buttons":BUTTONS,"axes":AXES,"paused":self.paused,
            "eyeHeight":{
                "metres":height("/avatar/eyeheight"),
                "adjustable": self.access.eye_height_writable && scaling_allowed,
                "defaultMetres":default_height,
                "min":height("/avatar/eyeheightmin"),
                "max":height("/avatar/eyeheightmax")
            },
            "eyes":wire::EYES,"gaze":self.gaze.held(),"trackers":wire::TRACKERS
        })
    }
}
