import { cn } from "@/lib/utils";

const variants = {
  default: "bg-primary text-primary-foreground shadow-xs hover:bg-primary/85",
  secondary: "bg-secondary text-secondary-foreground hover:bg-secondary/70",
  outline: "border border-input bg-background shadow-xs hover:bg-accent hover:text-accent-foreground",
  ghost: "hover:bg-accent hover:text-accent-foreground",
  destructive: "bg-destructive text-white shadow-xs hover:bg-destructive/85 dark:bg-destructive/60",
  link: "underline decoration-foreground/30 underline-offset-4 hover:decoration-current",
};

const sizes = {
  sm: "h-8 gap-1.5 px-3 text-[13px] pointer-coarse:h-10",
  default: "h-9 gap-2 px-3.5 text-sm pointer-coarse:h-11",
  lg: "h-11 gap-2 px-5 text-base",
  icon: "size-9 text-sm pointer-coarse:size-11",
};

type Look = { variant?: keyof typeof variants; size?: keyof typeof sizes };

/** The same look for a link: `<a className={buttonStyles({ variant: "outline" })}>`. */
export function buttonStyles({ variant = "default", size = "default" }: Look = {}) {
  return cn(
    "relative inline-flex shrink-0 cursor-pointer items-center justify-center rounded-lg font-medium whitespace-nowrap outline-none select-none",
    "transition-[background-color,color,box-shadow,translate] duration-100 active:translate-y-px",
    "focus-visible:ring-3 focus-visible:ring-ring/50 disabled:pointer-events-none disabled:opacity-50 aria-busy:cursor-default",
    "[&_svg]:size-4 [&_svg]:shrink-0",
    variants[variant],
    sizes[size],
  );
}

type ButtonProps = React.ComponentProps<"button"> & {
  /** Use "default" once in each view, for the main action. */
  variant?: "default" | "secondary" | "outline" | "ghost" | "destructive" | "link";
  /** With "icon", add an `aria-label`. */
  size?: "sm" | "default" | "lg" | "icon";
  /** Shows a spinner in place of the label. The button keeps its width and the focus, and ignores more clicks. */
  loading?: boolean;
};

export function Button({ variant, size, loading = false, type = "button", className, onClick, children, ...props }: ButtonProps) {
  return (
    <button
      type={type}
      aria-busy={loading || undefined}
      aria-disabled={loading || undefined}
      onClick={loading ? (event) => event.preventDefault() : onClick}
      className={cn(buttonStyles({ variant, size }), className)}
      {...props}
    >
      {loading && (
        <span aria-hidden className="absolute inset-0 grid place-items-center">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" className="animate-spin">
            <circle cx="8" cy="8" r="6" className="opacity-25" />
            <path d="M8 2a6 6 0 0 1 6 6" />
          </svg>
        </span>
      )}
      <span className={cn("inline-flex items-center gap-[inherit]", loading && "opacity-0")}>{children}</span>
    </button>
  );
}
