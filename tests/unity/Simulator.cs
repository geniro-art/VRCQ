// Run the production event handlers against an in-memory SDK, outside Unity.
// check.py also compiles the two real assemblies against Unity + VRChat.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.CompilerServices;
using Newtonsoft.Json.Linq;
using UnityEngine;
using UnityEditor;
using VRC.Core;
using VRC.SDK3A.Editor;
using VRC.SDKBase.Editor;
using VRCQ;
using VRCQ.Editor;

internal static class Simulator
{
    private const string Id = "avtr_12345678-1234-1234-1234-123456789abc";
    private const string Other = "avtr_12345678-1234-1234-1234-123456789def";
    private static int checks;

    private static void Check(bool success, string name)
    {
        if (!success) throw new Exception(name);
        checks++;
    }

    private static void Reject(Action action, string name)
    {
        try { action(); }
        catch (Exception) { checks++; return; }
        throw new Exception(name);
    }

    public static void Main(string[] args)
    {
        var data = args[0];
        VRCQ.Editor.Environment.LocalDirectory = data;
        if (data == System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData))
            throw new Exception("Refusing to use real user data");
        string dir = Path.Combine(data, "VRCQ", "Avatars");
        string path = Path.Combine(dir, Id + ".json");
        string other = Path.Combine(dir, Other + ".json");
        string companion = File.ReadAllText(args[1]);
        var sdk = VRCSdkControlPanel.builder;
        var root = new GameObject { manager = new PipelineManager { blueprintId = Id } };
        var child = new GameObject { path = "Assets/VRCQ Emotes.prefab" };
        var inactive = new GameObject { path = "Assets/Disabled.prefab", activeInHierarchy = false };
        root.components.AddRange(new object[] { new Transform(child), new Transform(child), new Transform(inactive) });
        var marker = new VRCQManifest
        {
            displayName = "Light",
            manifests = new [] { new TextAsset(companion) },
            controls = new [] { new VRCQManifest.Control
                { parameter = "Lamp", kind = VRCQManifest.Kind.Hold, key = VRCQManifest.Key.MouseLeft } }
        };
        AssetDatabase.files["Assets/Disabled.vrcq.json"] = new TextAsset("{}");
        AssetDatabase.files["Assets/VRCQ Emotes.vrcq.json"] = new TextAsset(companion);
        RuntimeHelpers.RunClassConstructor(typeof(VRCQUpload).TypeHandle);
        EditorApplication.delayCall();
        VRCSdkControlPanel.Open();

        sdk.Begin(root, true);
        Check(!File.Exists(path), "Nothing saved on test start");
        sdk.BuildError();
        sdk.Built();
        Check(!File.Exists(path), "Failed build ignored");
        sdk.Begin(root, true);
        sdk.Built();
        var first = File.ReadAllText(path);
        var bundle = JObject.Parse(first);
        Check((string)bundle["avatar"] == Id && (int)bundle["version"] == 1, "Build and Test linked");
        Check(bundle["manifests"].Count() == 1 && (string)bundle["manifests"][0]["name"] == "Emotes",
            "Only one active companion, no component");
        root.components.Add(marker);
        sdk.Begin(root, false);
        sdk.Built();
        Check(first == File.ReadAllText(path), "Publish build alone does not sync");
        sdk.Uploading();
        sdk.UploadError();
        sdk.Uploaded(Id);
        Check(first == File.ReadAllText(path), "Failed upload ignored");
        sdk.Begin(root, false);
        sdk.Built();
        sdk.Uploading();
        sdk.Uploaded(Other);
        Check(!File.Exists(other), "Mismatching ID rejected");
        sdk.Begin(root, false);
        sdk.Built();
        marker.controls[0].parameter = "ChangedAfterBuild";
        sdk.Uploading();
        sdk.Uploaded(Id);
        var second = File.ReadAllText(path);
        var manifests = JObject.Parse(second)["manifests"];
        Check(manifests.Count() == 2, "Marker and companion combined");
        Check((string)manifests[0]["controls"][0]["address"] == "/avatar/parameters/Lamp" &&
            (string)manifests[0]["controls"][0]["key"] == "MouseLeft", "Pre-build snapshot used");
        root.manager.blueprintId = "";
        sdk.Begin(root, false);
        sdk.Built();
        sdk.Uploading();
        sdk.Uploaded(Other);
        Check(File.Exists(other), "New ID assigned");
        root.manager.blueprintId = Id;
        marker.isActiveAndEnabled = false;
        AssetDatabase.files["Assets/VRCQ Emotes.vrcq.json"] = new TextAsset("{");
        sdk.Begin(root, true);
        sdk.Built();
        Check(File.ReadAllText(path) == second, "Malformed companion leaves last valid settings untouched");
        AssetDatabase.files.Clear();
        EditorPrefs.enabled = false;
        sdk.Begin(root, true);
        sdk.Built();
        Check(File.ReadAllText(path) == second, "Disabled sync");
        EditorPrefs.enabled = true;
        EditorUserBuildSettings.activeBuildTarget = BuildTarget.Android;
        sdk.Begin(root, true);
        sdk.Built();
        Check(File.ReadAllText(path) == second, "Android ignored");
        EditorUserBuildSettings.activeBuildTarget = BuildTarget.StandaloneWindows64;
        sdk.Begin(root, true);
        sdk.Built();
        Check(!File.Exists(path) && File.Exists(other), "Removal prunes own bundle only");
        child.path = "Assets/Geniro/HeavySniper/Desktop/LongrunDesktop.prefab";
        var longrun = File.ReadAllText(args[2]);
        AssetDatabase.files[Path.ChangeExtension(child.path, "vrcq.json")] = new TextAsset(longrun);
        sdk.Begin(root, false);
        sdk.Built();
        sdk.Uploading();
        sdk.Uploaded(Id);
        var weapons = JObject.Parse(File.ReadAllText(path))["manifests"];
        Check(weapons.Count() == 1 && JToken.DeepEquals(weapons[0], JObject.Parse(longrun)),
            "Desktop prefab binds the unmodified longrun profile once after upload");
        AssetDatabase.files.Clear();
        File.WriteAllText(path, companion);
        sdk.Begin(root, true);
        sdk.Built();
        Check(File.ReadAllText(path) == companion, "Non-bridge file retained");
        var clean = new VRCQBundle(Id);
        Check((string)weapons[0]["bindings"]["LR_ScopeZoom"] == "Alt" &&
            (string)weapons[0]["bindings"]["LR_Desktop"]["pulses"][1]["key"] == "T", "Unified defaults");
        Reject(() => clean.Add(VRCQBundle.Parse(longrun.Replace("\"Alt\"", "\"Run\""))), "Unknown key");
        Reject(() => clean.Add(VRCQBundle.Parse(longrun.Replace("\"MouseLeft\"", "\"MouseRight\""))), "Repeated key");
        Reject(() => clean.Add(VRCQBundle.Parse(longrun.Replace("\"modified\": 4", "\"modified\": 9"))), "Bad pulse");
        Reject(() => clean.Save(dir, "../bad"), "Traversal");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("VRCEmote", "bad*"))), "Wildcard");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("/avatar/parameters/", "/input/"))), "Wrong path");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("\"int\"", "\"start\""))), "Unknown operation");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("\"max\": 8", "\"max\": 0"))), "Empty range");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("\"max\": 8", "\"max\": 1.5"))), "Fractional int");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("\"max\": 8", "\"program\": \"test\""))), "Unknown field");
        Reject(() => clean.Add(VRCQBundle.Parse(companion.Replace("\"version\": 1", "\"version\":1,\"version\":2"))), "Duplicate name");
        Reject(() => clean.Add(VRCQBundle.Parse(new string(' ', 524289))), "Size cap");
        Check(Directory.GetFiles(dir, "*.tmp").Length == 0, "Temporary files removed");
        Console.WriteLine("PASS " + checks + " offline bridge checks");
    }
}

// Minimal test doubles. These are excluded from the distributed package.
namespace VRCQ.Editor
{
    internal static class Environment
    {
        public enum SpecialFolder { LocalApplicationData }
        public static string LocalDirectory;
        public static string GetFolderPath(SpecialFolder folder) => LocalDirectory;
    }
}
namespace UnityEngine
{
    public class DisallowMultipleComponent : Attribute {}
    public class AddComponentMenu : Attribute { public AddComponentMenu(string path) {} }
    public class Tooltip : Attribute { public Tooltip(string text) {} }
    public class MonoBehaviour
    {
        public bool isActiveAndEnabled = true;
        public string name;
        public GameObject gameObject;
        public T GetComponent<T>() where T:class => gameObject.GetComponent<T>();
        public static implicit operator bool(MonoBehaviour o) => o != null;
    }
    public class TextAsset : MonoBehaviour { public string text; public TextAsset(string s) => text = s; }
    public class Transform : MonoBehaviour { public Transform(GameObject go) => gameObject = go; }
    public class GameObject
    {
        public bool activeInHierarchy = true;
        public string path;
        public PipelineManager manager;
        public List<object> components = new List<object>();
        public T GetComponent<T>() where T:class => manager as T;
        public T GetComponentInParent<T>(bool all) where T:class => default;
        public T[] GetComponentsInChildren<T>(bool all) => components.OfType<T>().ToArray();
    }
    public static class Debug { public static void Log(string s) {} public static void LogWarning(string s) {} }
}
namespace UnityEditor
{
    public class InitializeOnLoad : Attribute {}
    public class MenuItem : Attribute { public MenuItem(string path, bool check = false) {} }
    public static class Menu { public static void SetChecked(string path, bool b) {} }
    public static class EditorApplication { public static Action delayCall; }
    public static class Selection { public static GameObject activeGameObject => null; }
    public static class EditorPrefs
    {
        public static bool enabled = true;
        public static bool GetBool(string k, bool d) => enabled;
        public static void SetBool(string k, bool v) => enabled = v;
    }
    public static class PrefabUtility
    {
        public static bool IsAnyPrefabInstanceRoot(GameObject g) => g.path != null;
        public static string GetPrefabAssetPathOfNearestInstanceRoot(GameObject g) => g.path;
    }
    public static class AssetDatabase
    {
        public static Dictionary<string, TextAsset> files = new Dictionary<string, TextAsset>();
        public static T LoadAssetAtPath<T>(string path) where T:class =>
            files.TryGetValue(path, out var value) ? value as T : null;
    }
    public enum BuildTarget { StandaloneWindows64, Android }
    public static class EditorUserBuildSettings { public static BuildTarget activeBuildTarget = BuildTarget.StandaloneWindows64; }
}
namespace VRC.SDKBase { public interface IEditorOnly {} }
namespace VRC.SDKBase.Editor
{
    public static class VRC_SdkBuilder { public enum BuildType { Test, Publish } public static BuildType ActiveBuildType; }
}
namespace VRC.Core { public class PipelineManager { public string blueprintId; } }
namespace VRC.SDK3.Avatars.Components { public class VRCAvatarDescriptor : MonoBehaviour {} }
namespace VRC.SDK3A.Editor
{
    public class IVRCSdkAvatarBuilderApi
    {
        public event EventHandler<object> OnSdkBuildStart;
        public event EventHandler OnSdkUploadStart;
        public event EventHandler<string> OnSdkBuildSuccess, OnSdkBuildError, OnSdkUploadSuccess, OnSdkUploadFinish, OnSdkUploadError;
        public void Begin(GameObject root, bool test)
        {
            VRC_SdkBuilder.ActiveBuildType = test ? VRC_SdkBuilder.BuildType.Test : VRC_SdkBuilder.BuildType.Publish;
            OnSdkBuildStart(this, root);
        }
        public void Built() => OnSdkBuildSuccess(this, "path");
        public void BuildError() => OnSdkBuildError(this, "error");
        public void Uploading() => OnSdkUploadStart(this, EventArgs.Empty);
        public void UploadError() => OnSdkUploadError(this, "error");
        public void Uploaded(string id) { OnSdkUploadSuccess(this, id); OnSdkUploadFinish(this, ""); }
    }
}
public static class VRCSdkControlPanel
{
    public static object window = new object();
    public static IVRCSdkAvatarBuilderApi builder = new IVRCSdkAvatarBuilderApi();
    public static event EventHandler OnSdkPanelEnable;
    public static void Open() => OnSdkPanelEnable(null, EventArgs.Empty);
    public static bool TryGetBuilder<T>(out T instance) where T:class { instance = builder as T; return true; }
}
