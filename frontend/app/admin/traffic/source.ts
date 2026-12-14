export function sourceName(source: string) {
  return source === ":internal"
    ? "站内跳转"
    : source === ":unknown"
      ? "无来源"
      : source.replace(/^:utm:/, "UTM · ");
}
