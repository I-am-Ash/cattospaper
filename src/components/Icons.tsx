import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement>;

function StrokeIcon({ children, ...props }: IconProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      width="1em"
      height="1em"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...props}
    >
      {children}
    </svg>
  );
}

export function CatMark({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="6 4 52 60" fill="currentColor" aria-hidden="true">
      <path fillRule="evenodd" d="M14 52V12l13 11h10l13-11v40q0 4-4 4H18q-4 0-4-4ZM20.5 36a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0ZM36.5 36a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0-7 0ZM29 44h6l-3 4Z" />
    </svg>
  );
}

export function PlayIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M8 5.5 18.5 12 8 18.5Z" fill="currentColor" stroke="none" />
    </StrokeIcon>
  );
}

export function PauseIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <rect x="6.5" y="5.5" width="3.8" height="13" rx="1.2" fill="currentColor" stroke="none" />
      <rect x="13.7" y="5.5" width="3.8" height="13" rx="1.2" fill="currentColor" stroke="none" />
    </StrokeIcon>
  );
}

export function PlusIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M12 5v14M5 12h14" />
    </StrokeIcon>
  );
}

export function RefreshIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M20 11a8 8 0 0 0-14.3-4.9L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.9L20 16M20 20v-4h-4" />
    </StrokeIcon>
  );
}

export function MinusIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M5 12h14" />
    </StrokeIcon>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="m6 6 12 12M18 6 6 18" />
    </StrokeIcon>
  );
}

export function TrashIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M4.5 7h15M9.5 7V4.8h5V7M6.8 7l.8 12.2h8.8L17.2 7M10 10.5v5M14 10.5v5" />
    </StrokeIcon>
  );
}

export function FilmIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <rect x="3.5" y="5" width="17" height="14" rx="2.5" />
      <path d="M8 5v14M16 5v14M3.5 9.5H8M3.5 14.5H8M16 9.5h4.5M16 14.5h4.5" />
    </StrokeIcon>
  );
}

export function MonitorIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <rect x="3" y="4.5" width="18" height="12" rx="2" />
      <path d="M8.5 20h7M12 16.5V20" />
    </StrokeIcon>
  );
}

export function StarIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path
        d="m12 4.3 2.2 4.8 5.2.6-3.9 3.5 1.1 5.1L12 15.8l-4.6 2.5 1.1-5.1-3.9-3.5 5.2-.6Z"
        fill="currentColor"
        stroke="none"
      />
    </StrokeIcon>
  );
}

export function AlertIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M12 4 3.6 19h16.8ZM12 9.5v4.2M12 16.5h.01" />
    </StrokeIcon>
  );
}

export function FlaskIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M9.5 4h5M10 4v5.2L5.2 17a2.4 2.4 0 0 0 2.1 3.5h9.4a2.4 2.4 0 0 0 2.1-3.5L14 9.2V4M7.3 14.5h9.4" />
    </StrokeIcon>
  );
}

export function ChevronIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="m9 5.5 6.5 6.5L9 18.5" />
    </StrokeIcon>
  );
}

export function CheckIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="m5 12.5 4.3 4.3L19 7.3" />
    </StrokeIcon>
  );
}

export function CropIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M7 3.5V17h13.5M3.5 7H17v13.5" />
    </StrokeIcon>
  );
}

export function ArrowUpRightIcon(props: IconProps) {
  return (
    <StrokeIcon {...props}>
      <path d="M7 17 17 7M8.5 7H17v8.5" />
    </StrokeIcon>
  );
}
