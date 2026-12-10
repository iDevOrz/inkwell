import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";

export function Field({ label, hint, multiline, ...props }: React.ComponentProps<"input"> & {
  label: string;
  hint?: string;
  multiline?: number;
}) {
  return (
    <label className="grid gap-2 text-sm font-medium">
      {label}
      {multiline ? (
        <Textarea name={props.name} defaultValue={props.defaultValue} rows={multiline} required={props.required} />
      ) : (
        <Input {...props} />
      )}
      {hint && <span className="text-xs font-normal text-muted-foreground">{hint}</span>}
    </label>
  );
}

export function SelectField({ label, children, ...props }: React.ComponentProps<"select"> & { label: string }) {
  return <label className="grid gap-2 text-sm font-medium">{label}
    <select {...props} className="h-9 rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-ring">{children}</select>
  </label>;
}
