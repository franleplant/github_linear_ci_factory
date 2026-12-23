// Jupyter notebooks: text, code, and what the code printed or drew when it was last run.
import { t } from "../../text";
import { CodeSnippet, Notice, Said } from "../../ui";

type Text = string | string[] | undefined;
type Output = { output_type?: string; text?: Text; data?: Record<string, Text>; ename?: string; evalue?: string };
type Cell = { cell_type?: string; source?: Text; outputs?: Output[]; execution_count?: number | null };
type Book = { cells?: Cell[]; metadata?: { language_info?: { name?: string }; kernelspec?: { language?: string } } };

const joined = (x: Text): string => (Array.isArray(x) ? x.join("") : (x ?? ""));

function Shown(p: { output: Output }) {
  const { data = {}, text, ename, evalue } = p.output;
  const image = ["image/png", "image/jpeg", "image/gif"].find((k) => data[k]);
  if (image) return <img src={`data:${image};base64,${joined(data[image]).replace(/\s/g, "")}`} alt={joined(data["text/plain"]) || t("Picture made by this cell")} />;
  if (data["text/markdown"]) return <Said text={joined(data["text/markdown"])} />;
  const plain = ename ? `${ename}: ${evalue ?? ""}` : joined(text) || joined(data["text/plain"]);
  // HTML in a notebook can hold anything, so its plain form is shown.
  return plain ? (
    <pre dir="ltr" tabIndex={0}>
      {plain}
    </pre>
  ) : null;
}

export function Notebook(p: { text: string }) {
  let book: Book | undefined;
  try {
    book = JSON.parse(p.text) as Book;
  } catch {
    // Said below.
  }
  if (!Array.isArray(book?.cells))
    return (
      <Notice title={t("This notebook cannot be read")}>
        <p>{t("The file is not complete. Show it as text to see what is in it.")}</p>
      </Notice>
    );
  const language = book.metadata?.language_info?.name ?? book.metadata?.kernelspec?.language ?? "python";
  return (
    <div className="sheet notebook">
      {book.cells.map((c, i) =>
        c.cell_type === "code" ? (
          <div key={i} className="cell">
            <span className="mono muted small">{c.execution_count ?? ""}</span>
            <div className="said">
              <CodeSnippet text={joined(c.source)} language={language} />
              {c.outputs?.map((o, n) => (
                <Shown key={n} output={o} />
              ))}
            </div>
          </div>
        ) : (
          <div key={i} className="cell">
            <span />
            <Said text={joined(c.source)} />
          </div>
        ),
      )}
    </div>
  );
}
