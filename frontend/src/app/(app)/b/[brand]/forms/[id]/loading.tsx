import { Skeleton } from "@/components/ui/skeleton"

export default function FormLoading() {
  return (
    <div className="mx-auto flex w-full max-w-7xl flex-col gap-6 p-4 md:p-6 lg:p-8">
      <div className="flex flex-col gap-2">
        <Skeleton className="h-8 w-56" />
        <Skeleton className="h-4 w-72" />
      </div>
      <Skeleton className="h-8 w-full max-w-sm" />
      <Skeleton className="h-96 rounded-xl" />
    </div>
  )
}
