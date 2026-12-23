// The documentation is Markdown we wrote. What people write is shown by `Said`, which also turns
// references into links; here `ticket:k3f9` is an example and stays as it is.
import ReactMarkdown from "react-markdown";
import { Link } from "react-router";
import remarkGfm from "remark-gfm";

/** `to` turns a link in the text into an address in the documentation, or leaves it to the browser. */
export function Markdown(p: { text: string; to: (href: string) => string | undefined }) {
  return (
    <div className="said documentation">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ href = "", children }) => {
            const inside = p.to(href);
            return inside ? <Link to={inside}>{children}</Link> : <a href={href}>{children}</a>;
          },
          pre: ({ children }) => (
            <pre dir="ltr" tabIndex={0}>
              {children}
            </pre>
          ),
        }}
      >
        {p.text}
      </ReactMarkdown>
    </div>
  );
}
