using System;
using UnityEngine;
using VRC.SDKBase;

namespace VRCQ
{
    // The SDK removes the marker and its TextAsset references from the uploaded copy.
    [DisallowMultipleComponent, AddComponentMenu("Geniro/longrun/VRCQ Manifest")]
    public sealed class VRCQManifest : MonoBehaviour, IEditorOnly
    {
        public enum Kind { Toggle, Hold, Float, Int }
        public enum Key
        {
            None, MouseLeft, MouseRight, MouseMiddle, Mouse4, Mouse5, Space,
            F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
            Q, E, Digit1, Digit2, Digit3, Alt
        }

        [Serializable]
        public sealed class Control
        {
            [Tooltip("Expression parameter name. VRCQ adds /avatar/parameters/ automatically.")]
            public string parameter;
            [Tooltip("Leave empty to use the parameter name.")]
            public string label;
            public Kind kind;
            [Tooltip("Optional shortcut for Hold or Toggle, subject to VRCQ input permission.")]
            public Key key;
            public float min;
            public float max = 1;
        }

        [Tooltip("Leave empty to use the GameObject name.")]
        public string displayName;
        public Control[] controls = Array.Empty<Control>();
        [Tooltip("Optional VRCQ manifest JSON files. All active markers on the avatar are combined.")]
        public TextAsset[] manifests = Array.Empty<TextAsset>();
    }
}
