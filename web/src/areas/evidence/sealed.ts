/** What a page that others wrote may do in its frame: run what it brought along, and nothing over the network. */
const allowed = ["default-src 'none'", "script-src 'unsafe-inline' 'unsafe-eval' blob:", "style-src 'unsafe-inline'", "img-src data: blob:", "media-src data: blob:", "font-src data:", "worker-src blob:", "form-action 'none'", "base-uri 'none'"].join("; ");

/** The page with its limits before anything of its own, so that nothing in it runs without them. */
export const sealed = (html: string): string =>
  `<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${allowed}"><meta http-equiv="x-dns-prefetch-control" content="off">${html}`;
