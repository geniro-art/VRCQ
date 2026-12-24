//! Spout2 SharedTextureInfo and D3D11 texture sharing. Access only the fixed
//! local sender. Never fall back to another application or the active desktop.
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HMODULE, WAIT_ABANDONED, WAIT_OBJECT_0},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIKeyedMutex},
        },
        System::{
            Memory::{FILE_MAP_READ, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile},
            Threading::{
                MUTEX_MODIFY_STATE, OpenMutexW, ReleaseMutex, SYNCHRONIZATION_SYNCHRONIZE,
                WaitForSingleObject,
            },
        },
    },
    core::{Interface, w},
};

pub(super) struct Source {
    handle: u32,
    context: ID3D11DeviceContext,
    shared: ID3D11Texture2D,
    staging: ID3D11Texture2D,
    width: usize,
    height: usize,
    rgba: bool,
}

// The first three 32-bit words of Spout2's SharedTextureInfo are its
// legacy DXGI handle, width and height. Do not keep the mapping alive.
fn sender() -> Option<[u32; 3]> {
    // SAFETY: the read-only view covers exactly three aligned words.
    unsafe {
        let file = OpenFileMappingW(FILE_MAP_READ.0, false, w!("VRCSender1")).ok()?;
        let view = MapViewOfFile(file, FILE_MAP_READ, 0, 0, 12);
        let _ = CloseHandle(file);
        if view.Value.is_null() {
            return None;
        }
        let info = view.Value.cast::<[u32; 3]>().read_volatile();
        let _ = UnmapViewOfFile(view);
        Some(info)
    }
}

impl Source {
    fn open([handle, width, height]: [u32; 3]) -> Option<Self> {
        if handle == 0 || !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
            return None;
        }
        // SAFETY: interfaces are created and used only on the capture thread.
        // OpenSharedResource validates the sender's handle. The descriptor of
        // the actual GPU resource determines all sizes used for readback.
        unsafe {
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .ok()?;
            let device = device?;
            let mut shared = None;
            device
                .OpenSharedResource::<ID3D11Texture2D>(
                    HANDLE(handle as usize as *mut _),
                    &mut shared,
                )
                .ok()?;
            let shared = shared?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            shared.GetDesc(&mut desc);
            if desc.Width != width
                || desc.Height != height
                || desc.MipLevels != 1
                || desc.ArraySize != 1
                || desc.SampleDesc.Count != 1
            {
                return None;
            }
            let rgba = match desc.Format {
                DXGI_FORMAT_R8G8B8A8_UNORM
                | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
                | DXGI_FORMAT_R8G8B8A8_TYPELESS => true,
                DXGI_FORMAT_B8G8R8A8_UNORM
                | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
                | DXGI_FORMAT_B8G8R8A8_TYPELESS
                | DXGI_FORMAT_B8G8R8X8_UNORM => false,
                _ => return None,
            };
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut staging = None;
            device
                .CreateTexture2D(&desc, None, Some(&mut staging))
                .ok()?;
            Some(Self {
                handle,
                context: context?,
                shared,
                staging: staging?,
                width: width as usize,
                height: height as usize,
                rgba,
            })
        }
    }

    fn copy(&self) -> bool {
        // SAFETY: both resources share a device, shape and format. Respect
        // keyed DXGI textures and the standard Spout sender access mutex.
        unsafe {
            let keyed = self.shared.cast::<IDXGIKeyedMutex>().ok();
            let mut mutex = None;
            if let Some(key) = &keyed {
                // WAIT_TIMEOUT is a non-negative HRESULT, but is not success.
                let result = (Interface::vtable(key).AcquireSync)(Interface::as_raw(key), 0, 5);
                if result.0 != 0 {
                    return false;
                }
            } else if let Ok(lock) = OpenMutexW(
                SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE,
                false,
                w!("VRCSender1_SpoutAccessMutex"),
            ) {
                if !matches!(WaitForSingleObject(lock, 5), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                    let _ = CloseHandle(lock);
                    return false;
                }
                mutex = Some(lock);
            }
            self.context.CopyResource(&self.staging, &self.shared);
            self.context.Flush();
            if let Some(key) = keyed {
                let _ = key.ReleaseSync(0);
            }
            if let Some(lock) = mutex {
                let _ = ReleaseMutex(lock);
                let _ = CloseHandle(lock);
            }
            true
        }
    }

    fn read(&self, edge: usize) -> Option<super::Frame> {
        // SAFETY: this single-subresource texture was created for CPU reads.
        // The slice covers only the mapped rows and is dropped before Unmap.
        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .ok()?;
            let pitch = mapped.RowPitch as usize;
            let data = if !mapped.pData.is_null() && pitch <= 65536 && pitch >= self.width * 4 {
                let rows =
                    std::slice::from_raw_parts(mapped.pData.cast::<u8>(), pitch * self.height);
                super::thumbnail(rows, self.width, self.height, pitch, self.rgba, edge)
            } else {
                None
            };
            self.context.Unmap(&self.staging, 0);
            data
        }
    }
}

pub(super) fn frame(source: &mut Option<Source>, edge: usize) -> Option<super::Frame> {
    let Some(info) = sender() else {
        *source = None;
        return None;
    };
    if source
        .as_ref()
        .is_none_or(|s| [s.handle, s.width as u32, s.height as u32] != info)
    {
        *source = Source::open(info);
    }
    let current = source.as_ref()?;
    if !current.copy() {
        return None;
    }
    let frame = current.read(edge);
    if frame.is_none() {
        *source = None
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use windows::Win32::Graphics::Dxgi::IDXGIResource;

    #[test]
    #[ignore = "requires an interactive Windows D3D11 device"]
    fn synthetic_shared_frame() {
        // Private GPU resource, no sender registration and no live VRChat input.
        unsafe {
            let mut device = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
            .unwrap();
            let device = device.unwrap();
            let desc = D3D11_TEXTURE2D_DESC {
                Width: 2,
                Height: 2,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                MiscFlags: D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 as u32,
                ..Default::default()
            };
            let pixels = [1u8, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255];
            let mut texture = None;
            device
                .CreateTexture2D(&desc, None, Some(&mut texture))
                .unwrap();
            let texture = texture.unwrap();
            let context = device.GetImmediateContext().unwrap();
            let writer = texture.cast::<IDXGIKeyedMutex>().unwrap();
            writer.AcquireSync(0, 100).unwrap();
            context.UpdateSubresource(&texture, 0, None, pixels.as_ptr().cast(), 8, 16);
            context.Flush();
            writer.ReleaseSync(0).unwrap();
            let shared = texture
                .cast::<IDXGIResource>()
                .unwrap()
                .GetSharedHandle()
                .unwrap();
            let source = Source::open([shared.0 as u32, 2, 2]).unwrap();
            assert!(source.copy());
            let image = source.read(640).unwrap().image;
            let bytes = STANDARD.decode(image.split_once(',').unwrap().1).unwrap();
            assert_eq!(
                &bytes[54..],
                &[1, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12, 0, 0]
            );
        }
    }
}
