// The type of an import with `?url&inline`: Vite gives a data URL of the file.
declare module '*?url&inline' {
  const dataUrl: string;
  export default dataUrl;
}
