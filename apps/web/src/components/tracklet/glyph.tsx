import { cn } from "cn";

/** One of the app's own SVG files, drawn in `color`. The markup is bundled, never user input. */
export function Glyph({
  svg,
  color,
  size,
  label,
  className,
}: {
  svg: string;
  color: string;
  size: number;
  label?: string;
  className?: string;
}) {
  return (
    <span
      className={cn("inline-flex shrink-0 [&>svg]:size-full", className)}
      style={{ color, width: size, height: size }}
      {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })}
      // biome-ignore lint/security/noDangerouslySetInnerHtml: bundled asset
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}
