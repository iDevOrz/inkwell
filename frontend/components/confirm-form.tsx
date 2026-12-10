"use client";

import { useRef } from "react";
import { Button } from "@/components/ui/button";
import { AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle, AlertDialogTrigger } from "@/components/ui/alert-dialog";

export function ConfirmForm({ path, csrf, label, message, fields }: {
  path: string; csrf: string; label: string; message?: string; fields?: Record<string, string>;
}) {
  const form = useRef<HTMLFormElement>(null);
  return (
    <form action={path} method="post" ref={form}>
      <input type="hidden" name="_csrf" value={csrf} />
      {Object.entries(fields ?? {}).map(([name, value]) => <input key={name} type="hidden" name={name} value={value} />)}
      {message ? <AlertDialog>
        <AlertDialogTrigger asChild><Button size="sm" variant="ghost" type="button">{label}</Button></AlertDialogTrigger>
        <AlertDialogContent>
          <AlertDialogHeader><AlertDialogTitle>{label}</AlertDialogTitle>
            <AlertDialogDescription>{message}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter><AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction onClick={() => form.current?.requestSubmit()}>确认</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog> : <Button size="sm" variant="ghost" type="submit">{label}</Button>}
    </form>
  );
}
