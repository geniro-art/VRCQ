#if UNITY_EDITOR_WIN
using System;
using System.Collections.Generic;
using System.IO;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEngine;
using VRC.Core;
using VRC.SDK3.Avatars.Components;
using VRC.SDK3A.Editor;
using VRC.SDKBase.Editor;

namespace VRCQ.Editor
{
    [InitializeOnLoad]
    internal static class VRCQUpload
    {
        private const string AutoMenu = "Geniro/longrun/VRCQ/Sync on Windows build";
        private const string AutoPref = "VRCQ.BindWindowsAvatars";
        private static bool Enabled => EditorPrefs.GetBool(AutoPref, true);
        private static IVRCSdkAvatarBuilderApi builder;
        private static VRCQBundle pending;
        private static string testId;
        private static bool uploading;

        static VRCQUpload()
        {
            VRCSdkControlPanel.OnSdkPanelEnable += (_, _) => Attach();
            EditorApplication.delayCall += Attach;
        }

        [MenuItem(AutoMenu)]
        private static void ToggleSync()
        {
            EditorPrefs.SetBool(AutoPref, !Enabled);
            if (!Enabled) Reset();
        }

        [MenuItem(AutoMenu, true)]
        private static bool ShowSetting()
        {
            Menu.SetChecked(AutoMenu, Enabled);
            return true;
        }

        private static void Attach()
        {
            try
            {
                if (VRCSdkControlPanel.window != null &&
                    VRCSdkControlPanel.TryGetBuilder<IVRCSdkAvatarBuilderApi>(out var next))
                    Bind(next);
            }
            catch (Exception e) { Warn(e); }
        }

        private static void Bind(IVRCSdkAvatarBuilderApi next)
        {
            if (next == null || ReferenceEquals(builder, next)) return;

            if (builder != null)
            {
                builder.OnSdkBuildStart -= Capture;
                builder.OnSdkBuildSuccess -= Built;
                builder.OnSdkBuildError -= Cancel;
                builder.OnSdkUploadStart -= Uploading;
                builder.OnSdkUploadSuccess -= Uploaded;
                builder.OnSdkUploadFinish -= Cancel;
                builder.OnSdkUploadError -= Cancel;
            }
            Reset();
            builder = next;
            builder.OnSdkBuildStart += Capture;
            builder.OnSdkBuildSuccess += Built;
            builder.OnSdkBuildError += Cancel;
            builder.OnSdkUploadStart += Uploading;
            builder.OnSdkUploadSuccess += Uploaded;
            builder.OnSdkUploadFinish += Cancel;
            builder.OnSdkUploadError += Cancel;
        }

        private static void Cancel(object sender, string message) => Reset();

        private static void Reset()
        {
            pending = null;
            testId = null;
            uploading = false;
        }

        private static void Capture(object sender, object target)
        {
            Reset();
            try
            {
                if (!Enabled || EditorUserBuildSettings.activeBuildTarget != BuildTarget.StandaloneWindows64 ||
                    !(target is GameObject root)) return;
                pending = Collect(root);
                // The SDK assigns a test blueprint before OnSdkBuildStart.
                // A publish build must wait for its separate upload-success event.
                if (VRC_SdkBuilder.ActiveBuildType == VRC_SdkBuilder.BuildType.Test)
                    testId = root.GetComponent<PipelineManager>()?.blueprintId;
            }
            catch (Exception e) { Reset(); Warn(e); }
        }

        private static void Built(object sender, string bundlePath)
        {
            if (testId != null) Complete(testId);
        }

        private static void Uploading(object sender, EventArgs args) => uploading = pending != null;

        private static void Uploaded(object sender, string id)
        {
            if (uploading) Complete(id);
            else Reset();
        }

        private static void Complete(string id)
        {
            var snapshot = pending;
            Reset();
            if (snapshot == null) return;
            try { if (Enabled) Save(snapshot, id); }
            catch (Exception e) { Warn(e); }
        }

        private static void Warn(Exception e) =>
            Debug.LogWarning("[VRCQ] Local settings were not updated. " + e.Message);

        private static void Save(VRCQBundle snapshot, string id)
        {
            string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            if (string.IsNullOrEmpty(local)) throw new IOException("LocalAppData is unavailable.");
            if (snapshot.Save(Path.Combine(local, "VRCQ", "Avatars"), id))
                Debug.Log("[VRCQ] Updated local controls for this avatar.");
        }

        private static VRCQBundle Collect(GameObject root)
        {
            var result = new VRCQBundle(root.GetComponent<PipelineManager>()?.blueprintId);
            var seen = new HashSet<TextAsset>();
            void Add(TextAsset asset)
            {
                if (!asset) throw new InvalidDataException("Missing VRCQ manifest reference.");
                if (!seen.Add(asset)) return;
                try { result.Add(VRCQBundle.Parse(asset.text)); }
                catch (Exception e) { throw new InvalidDataException(asset.name + " — " + e.Message, e); }
            }

            foreach (var marker in root.GetComponentsInChildren<VRCQManifest>(true))
            {
                if (!marker.isActiveAndEnabled) continue;
                if (marker.controls.Length != 0) result.Add(FromInspector(marker));
                foreach (var asset in marker.manifests) Add(asset);
            }

            // Authors can ship a companion JSON without a dependency on VRCQ scripts.
            foreach (var t in root.GetComponentsInChildren<Transform>(true))
            {
                if (!t.gameObject.activeInHierarchy || !PrefabUtility.IsAnyPrefabInstanceRoot(t.gameObject)) continue;
                string path = PrefabUtility.GetPrefabAssetPathOfNearestInstanceRoot(t.gameObject);
                if (string.IsNullOrEmpty(path)) continue;
                var companion = AssetDatabase.LoadAssetAtPath<TextAsset>(Path.ChangeExtension(path, ".vrcq.json"));
                if (companion) Add(companion);
            }
            return result;
        }

        internal static JObject FromInspector(VRCQManifest marker)
        {
            var controls = new JArray();
            var parameters = new JArray();
            foreach (var c in marker.controls)
            {
                string name = c.parameter ?? "";
                if (name.StartsWith(VRCQBundle.Prefix, StringComparison.Ordinal))
                    name = name.Substring(VRCQBundle.Prefix.Length);
                parameters.Add(name);
                var control = new JObject
                {
                    ["label"] = string.IsNullOrWhiteSpace(c.label) ? name : c.label,
                    ["address"] = VRCQBundle.Prefix + name,
                    ["kind"] = c.kind.ToString().ToLowerInvariant()
                };
                if (c.kind == VRCQManifest.Kind.Int || c.kind == VRCQManifest.Kind.Float)
                {
                    control["min"] = c.min;
                    control["max"] = c.max;
                }
                else if (c.key != VRCQManifest.Key.None) control["key"] = c.key.ToString();
                controls.Add(control);
            }
            return new JObject
            {
                ["version"] = 1,
                ["name"] = string.IsNullOrWhiteSpace(marker.displayName) ? marker.name : marker.displayName,
                ["requires"] = parameters,
                ["controls"] = controls
            };
        }

        [MenuItem("Geniro/longrun/VRCQ/Sync selected avatar")]
        private static void Sync()
        {
            try
            {
                var avatar = Selection.activeGameObject?.GetComponentInParent<VRCAvatarDescriptor>(true);
                if (!avatar) throw new InvalidOperationException("Select an uploaded avatar in the hierarchy.");
                var id = avatar.GetComponent<PipelineManager>()?.blueprintId;
                Save(Collect(avatar.gameObject), id);
            }
            catch (Exception e) { Warn(e); }
        }
    }
}
#endif
