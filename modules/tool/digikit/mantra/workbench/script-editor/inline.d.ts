// The type of an import of a script with `?raw`: Vite gives the text of the file.
declare module '*.gen?raw' {
  const text: string;
  export default text;
}
