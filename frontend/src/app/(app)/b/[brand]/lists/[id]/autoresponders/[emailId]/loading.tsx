import { Skeleton } from "@/components/ui/skeleton"

export default function AutoresponderEmailLoading() {
  return (
    <div className="flex flex-col">
      <div className="flex h-14 items-center gap-2 border-b px-4">
        <Skeleton className="h-8 w-64" />
        <Skeleton className="ml-auto h-8 w-40" />
      </div>
      <Skeleton className="h-[calc(100svh-7rem)] rounded-none" />
    </div>
  )
}
