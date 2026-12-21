using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;

namespace VRCQ.Editor
{
    // One immutable set of source data for a build. Resolve the final ID only on success.
    internal sealed class VRCQBundle
    {
        internal const string Prefix = "/avatar/parameters/";
        private const int MaxBytes = 512 * 1024;
        private static readonly UTF8Encoding Utf8 = new UTF8Encoding(false, true);
        private readonly string expectedId;
        private readonly JArray manifests = new JArray();
        private int bytes;

        internal VRCQBundle(string expectedId) => this.expectedId = expectedId;

        private static void Require(bool ok, string message)
        {
            if (!ok) throw new InvalidDataException(message);
        }

        private static void Fields(JObject value, params string[] allowed)
        {
            foreach (var p in value.Properties())
                Require(allowed.Contains(p.Name), "Unexpected field " + p.Name);
        }

        private static string Text(JToken token)
        {
            Require(token?.Type == JTokenType.String, "Expected a string");
            return (string)token;
        }

        private static void Label(JToken token)
        {
            string s = Text(token);
            Require(!string.IsNullOrWhiteSpace(s) && s.Count(c => !char.IsLowSurrogate(c)) <= 64,
                "Manifest names and labels must have 1–64 characters");
        }

        private static void Parameter(string s)
        {
            Require(!string.IsNullOrWhiteSpace(s) && Utf8.GetByteCount(s) <= 240 &&
                !s.StartsWith("/", StringComparison.Ordinal) &&
                !s.Any(c => char.IsControl(c) || "*?[]{}#,".Contains(c)), "Invalid parameter " + s);
        }

        private static float Number(JToken value, float fallback)
        {
            if (value == null) return fallback;
            Require(value.Type == JTokenType.Float || value.Type == JTokenType.Integer, "Expected a number");
            float n = (float)value;
            Require(!float.IsNaN(n) && !float.IsInfinity(n), "Invalid number");
            return n;
        }

        private static void ValidateControl(JObject c)
        {
            Require(c != null, "Missing control");
            Fields(c, "label", "address", "kind", "key", "min", "max", "optional");
            Require(c["optional"] == null || c["optional"].Type == JTokenType.Boolean, "Invalid optional flag");
            Label(c["label"]);
            string path = Text(c["address"]);
            Require(path.StartsWith(Prefix, StringComparison.Ordinal), "Only avatar parameters are supported");
            Parameter(path.Substring(Prefix.Length));
            string kind = Text(c["kind"]);
            string key = c["key"] == null ? "" : Text(c["key"]);
            float min = Number(c["min"], 0), max = Number(c["max"], 1);
            if (kind == "hold" || kind == "toggle")
            {
                Require(key == "" || ValidKey(key), "Unknown keyboard or mouse shortcut");
                return;
            }

            Require(kind == "float" || kind == "int", "Unknown control kind");
            Require((bool?)c["optional"] != true, "Only boolean controls can be optional");
            Require(key == "" && min < max && min >= -1e6 && max <= 1e6 &&
                (kind != "int" || (max % 1 == 0 && min % 1 == 0)), "Invalid slider range or shortcut");
        }

        private static bool ValidKey(string key) =>
            Regex.IsMatch(key, @"\A(Mouse(Left|Right|Middle|4|5)|Space|Alt|Q|E|Digit[1-3]|F([1-9]|1[0-2]))\z");

        private static void ValidateBindings(JObject manifest)
        {
            if (manifest["bindings"] == null) return;
            Require(manifest["bindings"] is JObject, "Expected bindings by parameter");
            foreach (var pair in ((JObject)manifest["bindings"]).Properties())
            {
                var c = manifest["controls"].SingleOrDefault(v => (string)v["address"] == Prefix + pair.Name);
                Require(c != null, "Unknown binding target");
                string kind = Text(c["kind"]);
                if (kind == "hold" || kind == "toggle")
                {
                    Require(string.IsNullOrEmpty((string)c["key"]) && ValidKey(Text(pair.Value)),
                        "Invalid or duplicate key");
                    continue;
                }

                var b = pair.Value as JObject;
                Require(kind == "int" && b != null, "Expected integer shortcuts");
                Fields(b, "when", "enabled", "rest", "modifier", "pulses");
                var gate = Text(b["when"]);
                Require(gate != pair.Name && manifest["requires"] is JArray names &&
                    names.Any(name => Text(name) == gate), "Invalid shortcut gate");
                Require(b["enabled"] is JArray values && values.Count >= 1 && values.Count <= 32 &&
                    values.All(v => v.Type == JTokenType.Integer && (long)v >= int.MinValue && (long)v <= int.MaxValue),
                    "Invalid gate values");
                Require(b["pulses"] is JArray pulses && pulses.Count >= 1 && pulses.Count <= 8, "Invalid pulses");
                float min = Number(c["min"], 0), max = Number(c["max"], 1);
                bool InRange(JToken v) => v?.Type == JTokenType.Integer && (int)v >= min && (int)v <= max;
                Require(min <= 0 && max >= 0 && InRange(b["rest"]), "Invalid shortcut rest");
                var keys = new System.Collections.Generic.HashSet<string>();
                var actions = new System.Collections.Generic.HashSet<int>();
                void CheckButton(JToken token, bool modifier)
                {
                    var button = token as JObject;
                    Require(button != null, "Missing shortcut");
                    Fields(button, "label", "key", "value", "modified");
                    Label(button["label"]);
                    string key = Text(button["key"]);
                    Require((ValidKey(key) || key == "T") && keys.Add(key), "Invalid or duplicate shortcut");
                    Require(InRange(button["value"]) && (modifier || actions.Add((int)button["value"])), "Invalid pulse value");
                    var extra = button["modified"];
                    Require(extra == null || extra.Type == JTokenType.Null || (!modifier && InRange(extra)), "Invalid modified value");
                }
                CheckButton(b["modifier"], true);
                foreach (var pulse in b["pulses"]) CheckButton(pulse, false);
            }
        }

        internal static JObject Parse(string json)
        {
            Require(Utf8.GetByteCount(json) <= MaxBytes, "Manifest exceeds 512 KiB");
            using var reader = new JsonTextReader(new StringReader(json.TrimStart('\uFEFF')))
                { MaxDepth = 12, DateParseHandling = DateParseHandling.None };
            var data = JObject.Load(reader, new JsonLoadSettings
                { DuplicatePropertyNameHandling = DuplicatePropertyNameHandling.Error });
            Require(!reader.Read(), "Unexpected data after manifest");
            return data;
        }

        internal void Add(JObject m)
        {
            Fields(m, "version", "name", "avatar", "requires", "controls", "bindings");
            Require(m["version"]?.Type == JTokenType.Integer && (int)m["version"] == 1, "Expected VRCQ version 1");
            Label(m["name"]);
            if (m["avatar"] != null && Text(m["avatar"]) != "")
                Require(ValidId(Text(m["avatar"])), "Invalid manifest avatar ID");
            if (m["requires"] != null)
            {
                Require(m["requires"] is JArray a && a.Count <= 64, "Invalid required parameters");
                foreach (var name in m["requires"]) Parameter(Text(name));
            }

            Require(m["controls"] is JArray items && items.Count >= 1 && items.Count <= 64,
                "Expected 1–64 controls");
            foreach (var control in m["controls"]) ValidateControl(control as JObject);
            var addresses = m["controls"].Select(c => (string)c["address"]).ToArray();
            Require(addresses.Distinct().Count() == addresses.Length, "Duplicate address in manifest");

            ValidateBindings(m);
            // Repeated instances of the same prefab commonly share a manifest.
            if (manifests.Any(existing => JToken.DeepEquals(m, existing))) return;
            bytes += Utf8.GetByteCount(m.ToString(Formatting.None));
            Require(manifests.Count < 64 && bytes <= MaxBytes, "Too many or too large VRCQ manifests");
            manifests.Add(m);
        }

        private static bool ValidId(string id) =>
            id != null && id.Length == 41 && id.StartsWith("avtr_", StringComparison.Ordinal) &&
            Guid.TryParseExact(id.Substring(5), "D", out _);

        // Only the bridge owns Avatars/<id>.json. User imports live separately.
        internal bool Save(string directory, string avatar)
        {
            Require(ValidId(avatar) && (string.IsNullOrEmpty(expectedId) || expectedId == avatar),
                "No matching avatar ID. Use an uploaded avatar.");
            foreach (var m in manifests)
            {
                string id = (string)m["avatar"];
                Require(string.IsNullOrEmpty(id) || id == avatar, "Manifest belongs to a different avatar");
            }

            string path = Path.Combine(directory, avatar + ".json");
            bool replace = File.Exists(path);
            if (replace)
            {
                Require(new FileInfo(path).Length <= MaxBytes, "Existing file exceeds 512 KiB");
                var old = Parse(File.ReadAllText(path, Utf8));
                Require((int?)old["version"] == 1 && (string)old["avatar"] == avatar &&
                    old["manifests"] is JArray, "Existing file is not a VRCQ bundle for this avatar");
            }
            if (manifests.Count == 0)
            {
                if (replace) File.Delete(path);
                return replace;
            }

            var bundle = new JObject { ["version"] = 1, ["avatar"] = avatar, ["manifests"] = manifests };
            byte[] encoded = Utf8.GetBytes(bundle.ToString(Formatting.None));
            Require(encoded.Length <= MaxBytes, "Bundle exceeds 512 KiB");
            Directory.CreateDirectory(directory);
            string tmp = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                File.WriteAllBytes(tmp, encoded);
                if (replace) File.Replace(tmp, path, null);
                else File.Move(tmp, path);
                return true;
            }
            finally
            {
                if (File.Exists(tmp)) File.Delete(tmp);
            }
        }
    }
}
