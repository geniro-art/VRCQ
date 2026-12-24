// Native code owns the release URLs, destination and setup flags.
interface InstallerCatalog {
  versions: string[]
  online: boolean
  installed: string | null
  // Versions whose setup accepts another folder.
  movable: string[]
  // An existing installation is always updated in place.
  current: string | null
  standard: string
  // Saved in VRCQ's settings. Empty to follow Windows.
  language: string
}
interface InstallerRemoval {
  folder: string
  version: string | null
  language: string
  // Already confirmed in VRCQ's settings.
  start: boolean
}
interface Window {
  catalog(data: InstallerCatalog): void
  chosen(folder: string): void
  downloaded(bytes: number, total: number): void
  preparing(): void
  installing(): void
  complete(saved: boolean): void
  removal(data: InstallerRemoval): void
  removed(): void
  failed(code: string): void
}
