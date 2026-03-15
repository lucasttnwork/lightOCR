.PHONY: dev backend frontend build install clean lint

# Run backend and frontend dev servers in parallel
dev:
	@echo "Starting backend + frontend dev servers ..."
	@trap 'kill 0' INT; \
		$(MAKE) backend & \
		$(MAKE) frontend & \
		wait

# Backend dev server with hot reload
backend:
	cd backend && uvicorn app.main:app --reload --host 0.0.0.0 --port 8000

# Frontend dev server
frontend:
	cd frontend && npm run dev

# Build frontend for production
build:
	cd frontend && npm run build

# Install all dependencies
install:
	pip install -r backend/requirements.txt
	cd frontend && npm install

# Remove build artifacts and data
clean:
	rm -rf frontend/dist frontend/node_modules
	rm -rf data/models data/bin
	rm -rf pages
	find . -type d -name __pycache__ -exec rm -rf {} + 2>/dev/null || true
	find . -name "*.pyc" -delete 2>/dev/null || true

# Lint backend code
lint:
	ruff check backend/
