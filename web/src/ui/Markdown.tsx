// Text people and agents wrote in Markdown. HTML inside it is shown as text and never run.
import ReactMarkdown from "react-markdown";
import { Link } from "react-router";
import remarkGfm from "remark-gfm";
import "./markdown.css";

/** `to` turns a link in the text into an address in the app, or leaves it to the browser. */
export function Markdown(p: { text: string; to?: (href: string) => string | undefined }) {
  return (
    <div className="markdown">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ href = "", children }) => {
            const inside = p.to?.(href);
            return inside ? (
              <Link to={inside}>{children}</Link>
            ) : (
              <a href={href} rel="noreferrer nofollow">
                {children}
              </a>
            );
          },
          table: ({ children }) => (
            <div className="scroll">
              <table>{children}</table>
            </div>
          ),
        }}
      >
        {p.text}
      </ReactMarkdown>
    </div>
  );
}
