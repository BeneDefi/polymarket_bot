import type { NextConfig } from "next";
import path from "node:path";

// Only add loader if the file exists
const LOADER = process.env.NODE_ENV === 'development' 
  ? path.resolve(__dirname, 'src/visual-edits/component-tagger-loader.js')
  : undefined;

const nextConfig: NextConfig = {
  images: {
    remotePatterns: [
      {
        protocol: 'https',
        hostname: '**',
      },
      {
        protocol: 'http',
        hostname: '**',
      },
    ],
  },
  outputFileTracingRoot: path.resolve(__dirname, '../../'),
  typescript: {
    ignoreBuildErrors: true,
  },
  eslint: {
    ignoreDuringBuilds: true,
  },
  // Only add turbopack rules in development and if loader exists
  ...(process.env.NODE_ENV === 'development' && LOADER ? {
    turbopack: {
      rules: {
        "*.{jsx,tsx}": {
          loaders: [LOADER]
        }
      }
    }
  } : {})
};

export default nextConfig;
