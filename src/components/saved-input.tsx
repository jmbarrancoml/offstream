import { useState } from "react";
import { Input } from "@/components/ui/input";

type SavedInputProps = Omit<React.ComponentProps<typeof Input>, "value" | "onChange"> & { value: string; onSave: (value: string) => void };

/** A field that saves when you leave it, or with Enter. */
export function SavedInput({ value, onSave, ...props }: SavedInputProps) {
  const [text, setText] = useState(value);
  // Something else changed it, like the settings of a file.
  const [saved, setSaved] = useState(value);
  if (saved !== value) {
    setSaved(value);
    setText(value);
  }
  return (
    <Input
      {...props}
      value={text}
      onChange={(event) => setText(event.target.value)}
      onBlur={() => text !== value && onSave(text.trim())}
      onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
    />
  );
}
