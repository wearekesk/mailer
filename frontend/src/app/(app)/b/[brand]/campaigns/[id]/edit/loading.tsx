import { Skeleton } from "@/components/ui/skeleton"

export default function EditLoading() {
  return (
    <div className="flex flex-col">
      <div className="flex h-14 items-center justify-center gap-4 border-b px-4">
        <Skeleton className="h-6 w-96 max-w-full" />
      </div>
      <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-8">
        <Skeleton className="h-10 w-1/2" />
        <Skeleton className="h-96" />
      </div>
    </div>
  )
}
