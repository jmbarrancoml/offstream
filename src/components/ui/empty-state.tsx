import { cn } from "@/lib/utils";

type EmptyStateProps = {
  icon?: React.ReactNode;
  /** What is missing, like "No invoices yet". */
  title: string;
  /** What will appear here, or why there is nothing. */
  text?: React.ReactNode;
  /** The button that fills it. */
  action?: React.ReactNode;
  className?: string;
};

export function EmptyState({ icon, title, text, action, className }: EmptyStateProps) {
  return (
    <div className={cn("flex w-full flex-col items-center px-6 py-10 text-center text-sm", className)}>
      {icon && <span className="mb-3 text-muted-foreground [&_svg]:size-6 [&_svg]:stroke-[1.5]">{icon}</span>}
      <p className="font-medium text-balance">{title}</p>
      {text && <p className="mt-1 max-w-xs text-pretty text-muted-foreground">{text}</p>}
      {action && <div className="mt-4 flex flex-wrap justify-center gap-2">{action}</div>}
    </div>
  );
}
