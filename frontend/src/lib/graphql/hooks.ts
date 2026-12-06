"use client"

import {
  useMutation,
  useQuery,
  useQueryClient,
  type UseMutationOptions,
  type UseQueryOptions,
} from "@tanstack/react-query"

import type { Sdk } from "@/gql/sdk"
import { toast } from "@/components/ui/toast"
import { errorMessage } from "./errors"
import { sdk } from "./sdk"

/** Operation names of the generated SDK; first element of every query key. */
export type OperationName = keyof Sdk

/**
 * TanStack Query over the generated SDK:
 * `useSdkQuery("Campaigns", { brandId, first: 25 })`.
 */
export function useSdkQuery<K extends OperationName>(
  operation: K,
  variables: Parameters<Sdk[K]>[0],
  options?: Omit<
    UseQueryOptions<Awaited<ReturnType<Sdk[K]>>, Error>,
    "queryKey" | "queryFn"
  >
) {
  return useQuery<Awaited<ReturnType<Sdk[K]>>, Error>({
    queryKey: variables === undefined ? [operation] : [operation, variables],
    queryFn: ({ signal }) => {
      const fn = sdk()[operation] as (
        vars: unknown,
        headers?: Record<string, string>,
        signal?: AbortSignal
      ) => Promise<Awaited<ReturnType<Sdk[K]>>>
      return fn(variables, undefined, signal)
    },
    ...options,
  })
}

export interface SdkMutationOptions<K extends OperationName>
  extends Omit<
    UseMutationOptions<Awaited<ReturnType<Sdk[K]>>, Error, Parameters<Sdk[K]>[0]>,
    "mutationFn"
  > {
  /** Query operation names to invalidate on success. */
  invalidate?: OperationName[]
  successMessage?: string | ((data: Awaited<ReturnType<Sdk[K]>>) => string)
  /** Show an error toast (default true). */
  toastOnError?: boolean
}

/** `useSdkMutation("CreateList", { invalidate: ["BrandLists"] })` → `mutate(vars)`. */
export function useSdkMutation<K extends OperationName>(
  operation: K,
  { invalidate, successMessage, toastOnError = true, onSuccess, onError, ...options }: SdkMutationOptions<K> = {}
) {
  const queryClient = useQueryClient()
  return useMutation<Awaited<ReturnType<Sdk[K]>>, Error, Parameters<Sdk[K]>[0]>({
    mutationFn: (variables) => {
      const fn = sdk()[operation] as (vars: unknown) => Promise<Awaited<ReturnType<Sdk[K]>>>
      return fn(variables)
    },
    ...options,
    onSuccess: async (data, variables, onMutateResult, context) => {
      if (invalidate?.length) {
        const names = new Set<string>(invalidate)
        await queryClient.invalidateQueries({
          predicate: (q) => typeof q.queryKey[0] === "string" && names.has(q.queryKey[0]),
        })
      }
      if (successMessage) {
        toast.add({
          title: typeof successMessage === "function" ? successMessage(data) : successMessage,
          type: "success",
        })
      }
      await onSuccess?.(data, variables, onMutateResult, context)
    },
    onError: (error, variables, onMutateResult, context) => {
      if (toastOnError) {
        toast.add({ title: "Something went wrong", description: errorMessage(error), type: "error" })
      }
      onError?.(error, variables, onMutateResult, context)
    },
  })
}
