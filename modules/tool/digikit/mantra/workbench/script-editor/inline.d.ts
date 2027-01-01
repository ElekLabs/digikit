// `import.meta.glob`: Vite gives the files of a folder.
interface ImportMeta {
  glob<T>(pattern: string, options: { query: string; import: string; eager: true }): Record<string, T>;
}
