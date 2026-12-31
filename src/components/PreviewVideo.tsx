import { useEffect, useRef } from "react";
import type { FitMode } from "../types";

interface PreviewVideoProps {
  src: string;
  fit: FitMode;
  playing: boolean;
  className: string;
  label?: string;
}

/**
 * Browser-only preview for mock mode. Native playback never goes through the
 * WebView; it lives in the Windows engine. This keeps autoplay and pause in
 * sync with the mock snapshot.
 */
export function PreviewVideo({ src, fit, playing, className, label }: PreviewVideoProps) {
  const ref = useRef<HTMLVideoElement>(null);

  useEffect(() => {
    const video = ref.current;
    if (!video) return;
    if (playing) {
      void video.play().catch(() => undefined);
    } else {
      video.pause();
    }
  }, [playing, src]);

  return (
    <video
      ref={ref}
      className={`${className} fit-${fit}`}
      src={src}
      autoPlay={playing}
      loop
      muted
      playsInline
      aria-label={label}
      aria-hidden={label ? undefined : true}
    />
  );
}
