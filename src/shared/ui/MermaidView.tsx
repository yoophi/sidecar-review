import { useEffect, useState } from "react";
import mermaid from "mermaid";

// Mermaid derives additional SVG colors from hex values, so resolve the app tokens first.
const styles = getComputedStyle(document.documentElement);
const token = (name: string) => styles.getPropertyValue(name).trim();
mermaid.initialize({
  startOnLoad: false,
  theme: "base",
  themeVariables: {
    fontFamily: token("--app-font"),
    fontSize: "15px",
    background: token("--card"),
    primaryColor: token("--secondary"),
    primaryTextColor: token("--foreground"),
    primaryBorderColor: token("--input"),
    lineColor: token("--muted-foreground"),
    edgeLabelBackground: token("--card"),
    actorBkg: token("--secondary"),
    actorTextColor: token("--foreground"),
    signalColor: token("--primary"),
    signalTextColor: token("--foreground"),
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
