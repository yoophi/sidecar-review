import { useEffect, useState } from "react";
import mermaid from "mermaid";

// Mermaid needs concrete colors even when WebKit is still loading the app stylesheet.
mermaid.initialize({
  startOnLoad: false,
  theme: "base",
  themeVariables: {
    fontFamily: "\"Geist Variable\", \"Apple SD Gothic Neo\", system-ui, sans-serif",
    fontSize: "15px",
    background: "#fdfcf8",
    primaryColor: "#e5ebe2",
    primaryTextColor: "#223a34",
    primaryBorderColor: "#7f8575",
    lineColor: "#545f54",
    edgeLabelBackground: "#fdfcf8",
    actorBkg: "#e5ebe2",
    actorTextColor: "#223a34",
    signalColor: "#244f42",
    signalTextColor: "#223a34",
  },
  flowchart: { useMaxWidth: false, nodeSpacing: 28, rankSpacing: 42 },
  sequence: { useMaxWidth: false, mirrorActors: false, width: 120, actorMargin: 32 },
  state: { useMaxWidth: false },
});
let count = 0;

export function MermaidView({ source }: { source: string }) {
  const [out, setOut] = useState<{ svg?: string; error?: string }>({});
  useEffect(() => {
    let current = true;
    setOut({});
    if (!source.trim()) return;
    // a new id for every render: mermaid first deletes the element that has the id, which would be our drawn chart
    mermaid
      .render(`mermaid-${count++}`, source)
      .then(({ svg }) => { if (current) setOut({ svg }); })
      .catch((e) => { if (current) setOut({ error: String(e) }); });
    return () => { current = false; };
  }, [source]);
  if (out.error) return <pre role="alert">{out.error}</pre>;
  // nothing to draw (blank source, or not rendered yet): no empty box
  if (!out.svg) return null;
  // mermaid sanitizes its SVG (securityLevel "strict" is the default)
  return <div className="mermaid" dangerouslySetInnerHTML={{ __html: out.svg }} />;
}
