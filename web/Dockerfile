# Web image: build the SPA, serve it with nginx (which also proxies the API).
FROM node:22-alpine AS build
WORKDIR /app
RUN corepack enable && apk add --no-cache git
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
# Embed the shared 0-i18n catalogs at the pinned rev (web/.0-i18n-ref). Without
# this the build is English-only (ZERO_I18N_DIR unset); releases embed the data.
RUN git clone --quiet https://github.com/forkable-co/0-i18n /0-i18n \
 && git -C /0-i18n checkout --quiet "$(cat .0-i18n-ref)"
ENV ZERO_I18N_DIR=/0-i18n
RUN pnpm build

FROM nginx:alpine
COPY --from=build /app/dist /usr/share/nginx/html
COPY deploy/nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80
