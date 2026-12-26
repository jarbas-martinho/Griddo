# The site as Cloudflare serves it, at http://127.0.0.1:8787: docker compose up --build site
# The full image, because the server of Cloudflare needs the certificates of the system.
FROM node:24-bookworm
WORKDIR /site
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
ENV WRANGLER_SEND_METRICS=false
RUN chown -R node:node /site
USER node
CMD ["npm", "run", "dev", "--", "--ip", "0.0.0.0", "--port", "8787"]
