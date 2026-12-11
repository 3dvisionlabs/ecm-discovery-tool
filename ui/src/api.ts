// Backend API: Tauri commands (app/src/lib.rs) and camera events.
import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Camera, IdentifyResult, PrepareSetIpResult, SetIpRequest, SetIpResult } from './shared/types';

const on = <T>(event: string, callback: (payload: T) => void): Promise<UnlistenFn> =>
  listen<T>(event, e => callback(e.payload));

export const appWindow = getCurrentWindow();

export const api = {
  onCameraFound: (callback: (camera: Camera) => void) => on('cameras:found', callback),
  onCameraUpdated: (callback: (camera: Camera) => void) => on('cameras:updated', callback),
  // Legacy mDNS entry merged into an FDP entry, or offline for too long
  onCameraRemoved: (callback: (id: string) => void) => on('cameras:removed', callback),
  getCameras: () => invoke<Camera[]>('get_cameras'),
  // Linux: title bar buttons from the desktop setting, e.g. "appmenu:minimize,maximize,close"
  decorationLayout: () => invoke<string | null>('decoration_layout'),
  onDecorationLayout: (callback: (layout: string | null) => void) => on('window:decoration-layout', callback),
  // Linux: window button icons of the desktop's icon theme, SVG markup by name
  windowIcons: () => invoke<Record<string, string>>('window_icons'),
  // Linux: the system's window menu at this page position, as on a native title bar
  showWindowMenu: (x: number, y: number) => {
    void invoke('show_window_menu', { x, y });
  },
  openCamera: (id: string) => {
    void invoke('open_camera', { id });
  },
  prepareSetIp: (id: string) => invoke<PrepareSetIpResult>('prepare_set_ip', { id }),
  // Store the key from the last prepareSetIp as trusted (user confirmed it)
  trustCamera: (id: string) => invoke<boolean>('trust_camera', { id }),
  setIp: (req: SetIpRequest) => invoke<SetIpResult>('set_ip', { req }),
  identify: (id: string) => invoke<IdentifyResult>('identify', { id }),
};
