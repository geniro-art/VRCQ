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
}
interface Window {
  catalog(data: InstallerCatalog): void
  chosen(folder: string): void
  downloaded(bytes: number, total: number): void
  preparing(): void
  installing(): void
  complete(saved: boolean): void
  failed(code: string): void
}
