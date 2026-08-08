import { z } from "zod"
import { CssLengthSchema, PageOrientationSchema } from "./primitives"

export const PageMarginsSchema = z.object({
  top: CssLengthSchema,
  right: CssLengthSchema,
  bottom: CssLengthSchema,
  left: CssLengthSchema,
})
export type PageMargins = z.infer<typeof PageMarginsSchema>

export const PageDimensionsSchema = z.object({
  width: CssLengthSchema,
  height: CssLengthSchema,
})
export type PageDimensions = z.infer<typeof PageDimensionsSchema>

export const PageConfigSchema = z.object({
  orientation: PageOrientationSchema.default("portrait"),
  dimensions: PageDimensionsSchema,
  margins: PageMarginsSchema,
})
export type PageConfig = z.infer<typeof PageConfigSchema>
