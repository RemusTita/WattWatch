# AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
# WattWatch web app image: a static Expo web export served by nginx.
#   docker build -t wattwatch-app --build-arg EXPO_PUBLIC_API_URL=http://localhost:8080 app
# The URL is baked in at build time (the browser calls it), and can still be
# changed on the sign-in screen.

FROM node:24-slim AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
ARG EXPO_PUBLIC_API_URL=http://localhost:8080
ENV EXPO_PUBLIC_API_URL=$EXPO_PUBLIC_API_URL
RUN npx expo export --platform web --output-dir dist

FROM nginx:1.27-alpine
COPY docker/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /app/dist /usr/share/nginx/html
EXPOSE 80
