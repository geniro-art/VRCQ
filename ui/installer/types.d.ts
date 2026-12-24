// Native code owns the release URLs, destination and setup flags.
interface InstallerCatalog {
  versions: string[]
  online: boolean
  installed: string | null
}
interface Window {
  catalog(data: InstallerCatalog): void
  downloaded(bytes: number, total: number): void
  preparing(): void
  installing(): void
  complete(saved: boolean): void
  failed(code: string): void
}
