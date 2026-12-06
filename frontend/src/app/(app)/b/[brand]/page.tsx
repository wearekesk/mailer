import { BrandDashboard } from "@/components/dashboard/brand-dashboard"

export default async function BrandDashboardPage({ params }: { params: Promise<{ brand: string }> }) {
  const { brand } = await params
  return <BrandDashboard brandId={decodeURIComponent(brand)} />
}
