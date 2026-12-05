import { AutoresponderEmailEditor } from "@/components/lists/autoresponder-email-editor"

export const metadata = { title: "Autoresponder email" }

export default async function AutoresponderEmailPage({
  params,
}: {
  params: Promise<{ brand: string; id: string; emailId: string }>
}) {
  const { brand, id, emailId } = await params
  return (
    <AutoresponderEmailEditor
      brandId={decodeURIComponent(brand)}
      listId={decodeURIComponent(id)}
      emailId={decodeURIComponent(emailId)}
    />
  )
}
