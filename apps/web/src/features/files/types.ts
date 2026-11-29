/** The type a file is sent as. Browsers leave some text formats unnamed. Pure. */
const BY_EXTENSION: Record<string, string> = {
  md: "text/markdown",
  csv: "text/csv",
  txt: "text/plain",
  log: "text/plain",
  json: "application/json",
  heic: "image/heic",
};

export function contentType(file: { name: string; type: string }): string {
  const extension = file.name.split(".").pop()?.toLowerCase() ?? "";
  return file.type || BY_EXTENSION[extension] || "application/octet-stream";
}

/** Whether a browser can show the file inside a text. */
export const isImage = (type: string) => /^image\/(png|jpeg|gif|webp)$/.test(type);

/** Ask for files with the browser's own dialog. Never settles if it is dismissed. */
export function pickFiles(): Promise<File[]> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    input.onchange = () => resolve([...(input.files ?? [])]);
    input.click();
  });
}
