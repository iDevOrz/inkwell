"use client";

import { useId } from "react";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";

export function FormSwitch({ name, enabled, children }: { name: string; enabled: boolean; children: React.ReactNode }) {
  const id = useId();
  return <div className="flex items-center gap-3">
    <Switch id={id} name={name} value="1" defaultChecked={enabled} />
    <Label htmlFor={id}>{children}</Label>
  </div>;
}
